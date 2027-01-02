use super::{TestResult, pages};
use inventory_core::inventory::ScopeOutcome;
use inventory_core::record::Exclusions;
use inventory_engine::inventory::PgStore;
use sqlx::PgPool;

#[derive(Clone, Copy)]
enum ChildEvidence {
    Observed,
    Partial,
    CompleteAbsent,
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn retiring_parent_preserves_current_children_and_unverified_scopes() -> TestResult {
    for evidence in [
        ChildEvidence::Observed,
        ChildEvidence::Partial,
        ChildEvidence::CompleteAbsent,
    ] {
        pages::run(async |store, pool, _| check_retirement(store, pool, evidence).await).await?;
    }
    Ok(())
}

async fn check_retirement(store: &PgStore, pool: &PgPool, evidence: ChildEvidence) -> TestResult {
    let root = pages::seed(store, "initial").await?;
    let parent = pages::observation("parent", [], Exclusions::none())?;
    let mut page = pages::terminal_page(root, vec![parent], 11);
    page.children
        .push(pages::work("initial", Some(pages::key("parent")?))?);
    store.commit_page(page).await?;
    let child = pages::claim(store, "initial", 12).await?;
    let row = pages::observation("child", [], Exclusions::none())?;
    store
        .commit_page(pages::terminal_page(child, vec![row], 13))
        .await?;
    store
        .seed_works(&[pages::work("first-miss", None)?])
        .await?;
    let resolved_root = pages::claim(store, "first-miss", 20).await?;
    store
        .commit_page(pages::terminal_page(resolved_root, Vec::new(), 21))
        .await?;
    let first: Vec<(String, i64)> =
        sqlx::query_as("SELECT id,missing_complete FROM inventory.resource_scopes ORDER BY id")
            .fetch_all(pool)
            .await?;
    assert_eq!(first, [("child".into(), 0), ("parent".into(), 0)]);

    seed_pair(store, "second-miss").await?;
    for _ in 0..2 {
        let lease = pages::claim(store, "second-miss", 30).await?;
        let next_child = lease.scope().parent().is_some();
        if next_child && matches!(evidence, ChildEvidence::Partial) {
            store
                .finish_scope(lease, ScopeOutcome::Partial, 31, None)
                .await?;
        } else {
            let observations = if next_child && matches!(evidence, ChildEvidence::Observed) {
                vec![pages::observation("child", [], Exclusions::none())?]
            } else {
                Vec::new()
            };
            store
                .commit_page(pages::terminal_page(lease, observations, 31))
                .await?;
        }
    }

    let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM inventory.resources ORDER BY id")
        .fetch_all(pool)
        .await?;
    let facets: Vec<String> =
        sqlx::query_scalar("SELECT id FROM inventory.resource_facets ORDER BY id")
            .fetch_all(pool)
            .await?;
    let scopes: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT id,observed_sweep,missing_complete FROM inventory.resource_scopes ORDER BY id",
    )
    .fetch_all(pool)
    .await?;
    let expected_ids = ["child", "parent"];
    assert_eq!(ids, expected_ids);
    assert_eq!(facets, expected_ids);
    let expected_scopes = match evidence {
        ChildEvidence::Observed => [
            ("child".into(), "second-miss".into(), 0),
            ("parent".into(), "initial".into(), 0),
        ],
        ChildEvidence::Partial | ChildEvidence::CompleteAbsent => [
            ("child".into(), "initial".into(), 0),
            ("parent".into(), "initial".into(), 0),
        ],
    };
    assert_eq!(scopes, expected_scopes);
    Ok(())
}

#[tokio::test]
async fn a_vanished_parent_takes_its_own_detail_and_child_rows_with_it() -> TestResult {
    pages::run(async |store, pool, _| {
        let root = pages::planned_seed(store, "listed").await?;
        let parent = pages::observation("parent", [], Exclusions::none())?;
        let owned = pages::observation("owned", [], Exclusions::none())?;
        let mut page = pages::terminal_page(root, vec![parent, owned], 11);
        page.children
            .push(pages::work("listed", Some(pages::key("parent")?))?);
        store.commit_page(page).await?;
        let detail = pages::claim(store, "listed", 12).await?;
        let rows = vec![
            pages::observation("parent", [], Exclusions::none())?,
            pages::observation("child", [], Exclusions::none())?,
            pages::observation("owned", [], Exclusions::none())?,
        ];
        store
            .commit_page(pages::terminal_page(detail, rows, 13))
            .await?;
        for (sweep, expected) in [
            ("first-miss", vec!["child", "owned", "parent"]),
            ("second-miss", vec!["owned"]),
            ("third", vec!["owned"]),
        ] {
            let resolved_root = pages::planned_seed(store, sweep).await?;
            let still_listed = pages::observation("owned", [], Exclusions::none())?;
            store
                .commit_page(pages::terminal_page(resolved_root, vec![still_listed], 20))
                .await?;
            let ids: Vec<String> =
                sqlx::query_scalar("SELECT id FROM inventory.resources ORDER BY id")
                    .fetch_all(pool)
                    .await?;
            assert_eq!(ids, expected, "after {sweep}");
        }
        for (column, label) in [("parent", "parent"), ("child", "child")] {
            let query = format!(
                "SELECT count(*) FROM inventory.resource_parents p \
                 WHERE NOT EXISTS(SELECT 1 FROM inventory.resources r \
                 WHERE (r.account,r.region,r.kind,r.id)=(p.{column}_account,p.{column}_region,p.{column}_kind,p.{column}_id))"
            );
            let orphans: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(query)).fetch_one(pool).await?;
            assert_eq!(orphans, 0, "rows without a live {label} row");
        }
        Ok(())
    })
    .await
}

async fn seed_pair(store: &PgStore, sweep: &str) -> TestResult {
    store
        .seed_works(&[
            pages::work(sweep, None)?,
            pages::work(sweep, Some(pages::key("parent")?))?,
        ])
        .await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn grouped_empty_pages_preserve_resources_without_retained_authority() -> TestResult {
    pages::run(async |store, pool, _| {
        for (name, at, observed) in [
            ("initial", 10, true),
            ("first-miss", 20, false),
            ("second-miss", 30, false),
        ] {
            let root = pages::seed(store, name).await?;
            let mut page = pages::terminal_page(root, Vec::new(), at - 1);
            for id in ["a", "b", "unverified"] {
                page.observations.push(pages::observation(id, [], Exclusions::none())?);
                page.children.push(pages::work(name, Some(pages::key(id)?))?);
            }
            store.commit_page(page).await?;
            let mut batch = Vec::new();
            for _ in 0..3 {
                let lease = pages::claim(store, name, at).await?;
                let parent = lease.scope().parent().ok_or("expected parent scope")?;
                if observed {
                    let id = format!("child-{}", parent.id);
                    let child = pages::observation(&id, [], Exclusions::none())?;
                    batch.push(pages::terminal_page(lease, vec![child], at + 1));
                } else if parent.id.as_str() == "unverified" {
                    store
                        .finish_scope(lease, ScopeOutcome::Partial, at + 1, None)
                        .await?;
                } else {
                    batch.push(pages::terminal_page(lease, Vec::new(), at + 1));
                }
            }
            let count = if observed { 3 } else { 2 };
            if batch.len() != count {
                return Err(format!(
                    "expected {count} grouped pages for {name}, got {}",
                    batch.len()
                )
                .into());
            }
            let committed = store.commit_pages(batch).await?.len();
            if committed != count {
                return Err(format!(
                    "expected {count} committed grouped pages for {name}, got {committed}"
                )
                .into());
            }
            let scopes: Vec<(String, i64)> = sqlx::query_as(
                "SELECT id, missing_complete FROM inventory.resource_scopes WHERE id LIKE 'child-%' ORDER BY id",
            )
            .fetch_all(pool)
            .await?;
            let expected = vec![
                ("child-a".to_owned(), 0),
                ("child-b".to_owned(), 0),
                ("child-unverified".to_owned(), 0),
            ];
            if scopes != expected {
                return Err(format!(
                    "resource scope retirement mismatch for {name}: expected {expected:?}, got {scopes:?}"
                )
                .into());
            }
        }
        for query in [
            "SELECT id FROM inventory.resources ORDER BY id",
            "SELECT id FROM inventory.resource_facets ORDER BY id",
        ] {
            let ids: Vec<String> = sqlx::query_scalar(query).fetch_all(pool).await?;
            let expected = ["a", "b", "child-a", "child-b", "child-unverified", "unverified"];
            if ids != expected {
                return Err(format!(
                    "expected resources and facets {expected:?}, got {ids:?}"
                )
                .into());
            }
        }
        Ok(())
    })
    .await
}
