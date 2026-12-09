use super::{TestResult, pages};
use inventory_core::inventory::{ScopeOutcome, Tag, TagCoverage, TagObservation};
use inventory_core::record::Exclusions;
use inventory_engine::inventory::{PageCommit, PgStore, StoreError, WorkLease};
use sqlx::PgPool;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_late_queue_failure_when_page_commits_then_every_page_write_rolls_back() -> TestResult
{
    pages::run(rollback).await
}

async fn rollback(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    let lease = pages::seed(store, "rollback").await?;
    sqlx::query(
        "ALTER TABLE inventory.work_queue ADD CONSTRAINT reject_page_token CHECK(token IS NULL)",
    )
    .execute(pool)
    .await?;
    let page = rollback_page(lease)?;
    let error = match store.commit_page(page).await {
        Err(error) => error,
        Ok(_) => return Err("constraint violation unexpectedly committed".into()),
    };
    assert!(error.to_string().contains("reject_page_token"));
    check_rollback(pool).await
}

fn rollback_page(lease: WorkLease) -> TestResult<PageCommit> {
    let observation = pages::observation("rollback", [], Exclusions::none())?;
    let mut page = pages::page(lease, vec![observation], 1, 2);
    page.tags.push(TagObservation::new(
        pages::key("rollback")?,
        TagCoverage::Complete,
        vec![Tag::new("a", "b")?],
    )?);
    page.children
        .push(pages::work("rollback", Some(pages::key("parent")?))?);
    Ok(page)
}

async fn check_rollback(pool: &PgPool) -> TestResult {
    let counts: (i64, i64, i64, i64, i64, i64, i64) = sqlx::query_as("SELECT (SELECT count(*) FROM inventory.resources),(SELECT count(*) FROM inventory.kind_0),(SELECT count(*) FROM inventory.resource_facets),(SELECT count(*) FROM inventory.tags),(SELECT count(*) FROM inventory.tag_observations),(SELECT count(*) FROM inventory.work_tokens),(SELECT count(*) FROM inventory.projection_outbox)")
        .fetch_one(pool)
        .await?;
    assert_eq!(counts, (0, 0, 0, 0, 0, 0, 0));
    let queue: Vec<(i64, i64)> =
        sqlx::query_as("SELECT state,generation FROM inventory.work_queue")
            .fetch_all(pool)
            .await?;
    assert_eq!(queue, vec![(1, 1)]);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn repeated_members_on_one_page_are_upserted_once_without_losing_distinct_members()
-> TestResult {
    pages::run(async |store, pool, _| {
        let lease = pages::seed(store, "members").await?;
        let mut page = pages::page(lease, Vec::new(), 1, 2);
        for id in ["a", "b", "a"] {
            let mut child = pages::work("members", Some(pages::key("parent")?))?;
            child.mark_scope_member(pages::key(id)?.id);
            page.children.push(child);
        }
        store.commit_page(page).await?;
        let members: Vec<(String, String, i64)> = sqlx::query_as(
            "SELECT member_id,observed_sweep,missing_complete FROM inventory.scope_members ORDER BY member_id",
        )
        .fetch_all(pool)
        .await?;
        assert_eq!(
            members,
            [("a".into(), "members".into(), 0), ("b".into(), "members".into(), 0)]
        );
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn retiring_members_keeps_a_child_with_a_live_member() -> TestResult {
    pages::run(async |store, pool, _| {
        list_members(
            store,
            "initial",
            10,
            &[
                ("a", "old"),
                ("a", "live"),
                ("b", "gone"),
                ("b", "also-gone"),
            ],
        )
        .await?;
        for _ in 0..2 {
            let lease = pages::claim(store, "initial", 12).await?;
            let parent = lease.scope().parent().ok_or("expected child scope")?;
            let id = format!("child-{}", parent.id);
            let row = pages::observation(&id, [], Exclusions::none())?;
            store
                .commit_page(pages::terminal_page(lease, vec![row], 13))
                .await?;
        }
        for (sweep, at, expected) in [
            ("first-miss", 20, &["child-a", "child-b"][..]),
            ("second-miss", 30, &["child-a"][..]),
        ] {
            list_members(store, sweep, at, &[("a", "live")]).await?;
            // An incomplete child listing cannot independently retire either resource.
            let lease = pages::claim(store, sweep, at + 2).await?;
            store
                .finish_scope(lease, ScopeOutcome::Partial, at + 3, None)
                .await?;
            let children: Vec<String> = sqlx::query_scalar(
                "SELECT id FROM inventory.resources WHERE id LIKE 'child-%' ORDER BY id",
            )
            .fetch_all(pool)
            .await?;
            assert_eq!(children, expected);
        }
        let members: Vec<String> =
            sqlx::query_scalar("SELECT member_id FROM inventory.scope_members")
                .fetch_all(pool)
                .await?;
        assert_eq!(members, ["live"]);
        Ok(())
    })
    .await
}

async fn list_members(
    store: &PgStore,
    sweep: &str,
    at: i64,
    members: &[(&str, &str)],
) -> TestResult {
    store.seed_works(&[pages::work(sweep, None)?]).await?;
    let lease = pages::claim(store, sweep, at).await?;
    let parents = ["a", "b"]
        .into_iter()
        .map(|id| pages::observation(id, [], Exclusions::none()))
        .collect::<TestResult<Vec<_>>>()?;
    let mut page = pages::terminal_page(lease, parents, at + 1);
    for &(parent, member) in members {
        let mut child = pages::work(sweep, Some(pages::key(parent)?))?;
        child.mark_scope_member(pages::key(member)?.id);
        page.children.push(child);
    }
    store.commit_page(page).await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_repeated_digest_when_page_commits_then_scope_is_partial_and_stops() -> TestResult {
    pages::run(repeated).await
}

async fn repeated(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    let lease = pages::seed(store, "repeated").await?;
    let observation = pages::observation("same", [], Exclusions::none())?;
    store
        .commit_page(pages::page(lease, vec![observation], 7, 2))
        .await?;
    let lease = pages::claim(store, "repeated", 3).await?;
    let observation = pages::observation("same", [], Exclusions::none())?;
    let result = store
        .commit_page(pages::page(lease, vec![observation], 7, 4))
        .await?;
    assert!(result.repeated_token);
    assert_eq!(result.next_generation, None);
    assert_eq!(result.stats, Default::default());
    let outcome: String = sqlx::query_scalar("SELECT outcome FROM inventory.scope_outcomes")
        .fetch_one(pool)
        .await?;
    assert_eq!(outcome, "partial");
    let queue: (i64, bool, i64) =
        sqlx::query_as("SELECT state,token IS NULL,lease_until FROM inventory.work_queue")
            .fetch_one(pool)
            .await?;
    assert_eq!(queue, (2, true, 0));
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_expired_generation_when_page_commits_then_stale_writer_cannot_mutate_data()
-> TestResult {
    pages::run(stale).await
}

async fn stale(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    let expired = pages::seed(store, "stale").await?;
    sqlx::query("UPDATE inventory.work_queue SET lease_until=0 WHERE sweep_id='stale'")
        .execute(pool)
        .await?;
    let current = pages::claim(store, "stale", 10_002).await?;
    let observation = pages::observation("stale", [], Exclusions::none())?;
    assert!(matches!(
        store
            .commit_page(pages::page(expired, vec![observation], 1, 10_003))
            .await,
        Err(StoreError::StaleLease)
    ));
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.resources")
        .fetch_one(pool)
        .await?;
    assert_eq!(count, 0);
    let observation = pages::observation("current", [], Exclusions::none())?;
    let result = store
        .commit_page(pages::page(current, vec![observation], 2, 10_003))
        .await?;
    assert_eq!(result.stats.resources_inserted, 1);
    Ok(())
}
