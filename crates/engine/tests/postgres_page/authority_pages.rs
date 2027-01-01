use super::TestResult;
use super::pages::{create_planned_manifest, key, observation, run, terminal_page, work};
use inventory_core::record::Exclusions;
use inventory_engine::inventory::{PgStore, SweepId, WorkSpec};
use sqlx::PgPool;

const FILLER: usize = 2_100;
const OWNER: &str = "zz-owner";

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn authoritative_misses_reach_scopes_beyond_the_first_staging_page() -> TestResult {
    run(async |store, pool, _| {
        sweep(store, pool, "observed", 1_000, true).await?;
        assert_eq!(misses(pool).await?, Some(0));
        sweep(store, pool, "missed-once", 100_000, false).await?;
        assert_eq!(misses(pool).await?, Some(1));
        sweep(store, pool, "missed-twice", 200_000, false).await?;
        assert_eq!(misses(pool).await?, None);
        Ok(())
    })
    .await
}

async fn sweep(
    store: &PgStore,
    pool: &PgPool,
    name: &str,
    start: i64,
    observe: bool,
) -> TestResult {
    let root = work(name, None)?;
    let id = create_planned_manifest(store, std::slice::from_ref(&root)).await?;
    store.seed_works(&[root]).await?;
    let mut at = start;
    let lease = store
        .claim(&id, at, 10_000)
        .await?
        .ok_or("missing root lease")?;
    let owner = observation(OWNER, [], Exclusions::default())?;
    let mut page = terminal_page(lease, vec![owner], at + 1);
    page.children = children(name)?;
    store.commit_page(page).await?;
    assert!(scopes_before_owner(pool, &id).await? > 1_000);
    while let Some(present_lease) = store.claim(&id, at + 2, 10_000).await? {
        at += 2;
        let next_owner = present_lease
            .scope()
            .parent()
            .is_some_and(|parent| parent.id.as_str() == OWNER);
        let observations = if observe && next_owner {
            vec![observation("retired", [], Exclusions::default())?]
        } else {
            Vec::new()
        };
        store
            .commit_page(terminal_page(present_lease, observations, at + 1))
            .await?;
    }
    let completed: i64 =
        sqlx::query_scalar("SELECT completed FROM inventory.sweeps WHERE sweep_id=$1")
            .bind(id.as_str())
            .fetch_one(pool)
            .await?;
    assert_eq!(completed, 1);
    Ok(())
}

fn children(name: &str) -> TestResult<Vec<WorkSpec>> {
    (0..FILLER)
        .map(|index| format!("a-{index:04}"))
        .chain([OWNER.to_owned()])
        .map(|parent| work(name, Some(key(&parent)?)))
        .collect()
}

async fn scopes_before_owner(pool: &PgPool, sweep: &SweepId) -> TestResult<i64> {
    Ok(sqlx::query_scalar(
        "SELECT count(*) FROM inventory.work_queue WHERE sweep_id=$1 AND scope_key < \
         (SELECT scope_key FROM inventory.work_queue \
          WHERE sweep_id=$1 AND position(convert_to($2,'UTF8') IN scope_key)>0)",
    )
    .bind(sweep.as_str())
    .bind(OWNER)
    .fetch_one(pool)
    .await?)
}

async fn misses(pool: &PgPool) -> TestResult<Option<i64>> {
    Ok(sqlx::query_scalar(
        "SELECT missing_complete FROM inventory.resource_scopes WHERE id='retired'",
    )
    .fetch_optional(pool)
    .await?)
}
