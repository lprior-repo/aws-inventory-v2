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
    let root = pages::claim(store, "first-miss", 20).await?;
    store
        .commit_page(pages::terminal_page(root, Vec::new(), 21))
        .await?;
    let first: Vec<(String, i64)> =
        sqlx::query_as("SELECT id,missing_complete FROM inventory.resource_scopes ORDER BY id")
            .fetch_all(pool)
            .await?;
    assert_eq!(first, [("child".into(), 0), ("parent".into(), 1)]);

    seed_pair(store, "second-miss").await?;
    for _ in 0..2 {
        let lease = pages::claim(store, "second-miss", 30).await?;
        let child = lease.scope().parent().is_some();
        if child && matches!(evidence, ChildEvidence::Partial) {
            store
                .finish_scope(lease, ScopeOutcome::Partial, 31, None)
                .await?;
        } else {
            let observations = if child && matches!(evidence, ChildEvidence::Observed) {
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
    match evidence {
        ChildEvidence::Observed => {
            assert_eq!(ids, ["child"]);
            assert_eq!(facets, ["child"]);
            assert_eq!(scopes, [("child".into(), "second-miss".into(), 0)]);
        }
        ChildEvidence::Partial => {
            assert_eq!(ids, ["child"]);
            assert_eq!(facets, ["child"]);
            assert_eq!(scopes, [("child".into(), "initial".into(), 0)]);
        }
        ChildEvidence::CompleteAbsent => {
            assert!(ids.is_empty());
            assert!(facets.is_empty());
            assert!(scopes.is_empty());
        }
    }
    Ok(())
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
