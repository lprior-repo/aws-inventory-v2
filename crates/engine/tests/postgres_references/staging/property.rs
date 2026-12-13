use super::*;
use inventory_engine::inventory::ProjectionAck;
use proptest::{
    prelude::*,
    test_runner::{FileFailurePersistence, TestRunner},
};
use std::cell::Cell;

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn generated_replacements_match_edge_and_projection_deltas() -> TestResult {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let db = rt.block_on(async { TestDatabase::create(&admin_url()?).await })?;
    let result = exercise(&rt, db.url());
    rt.block_on(db.finish())?;
    result
}

fn exercise(rt: &tokio::runtime::Runtime, url: &str) -> TestResult {
    let (store, pool) = rt.block_on(async {
        let pool = PgPool::connect(url).await?;
        let store = PgStore::create(
            &DatabaseUrl::parse(url)?,
            reference_registry()?,
            PgWriteConfig::new(1)?,
        )
        .await?;
        let targets = page(
            &store,
            "targets",
            B,
            vec![
                observation(B, "one", &named_arn(B, "one"))?,
                observation(B, "two", &named_arn(B, "two"))?,
            ],
            &[],
            true,
        )
        .await?;
        store.commit_page(targets).await?;
        Ok::<_, Box<dyn std::error::Error>>((store, pool))
    })?;
    let run = Cell::new(0_u64);
    let edits = prop::collection::vec(
        prop::sample::select(vec![None, Some("one"), Some("two"), Some("missing")]),
        1..9,
    );
    let mut runner = TestRunner::new(ProptestConfig {
        failure_persistence: Some(Box::new(FileFailurePersistence::Direct(
            "tests/postgres_references/staging/replacements.proptest-regressions",
        ))),
        ..ProptestConfig::default()
    });
    let result = runner.run(&edits, |edits| {
        let id = run.get();
        run.set(id.saturating_add(1));
        rt.block_on(check(&store, &pool, id, &edits))
            .map_err(|e| TestCaseError::fail(e.to_string()))
    });
    rt.block_on(async {
        store.close().await;
        pool.close().await;
    });
    result?;
    Ok(())
}

async fn check(store: &PgStore, pool: &PgPool, id: u64, edits: &[Option<&str>]) -> TestResult {
    // Restore the same starting state before every trace, including shrinks.
    let empty = unlinked(store, &format!("reset-{id}")).await?;
    store.commit_page(empty).await?;
    acknowledge(store).await?;
    let mut prior: Option<&str> = None;
    for (step, edit) in edits.iter().enumerate() {
        let sweep = format!("edit-{id}-{step}");
        let change = match edit {
            Some(target) => source_page(store, &sweep, "source", target).await?,
            None => unlinked(store, &sweep).await?,
        };
        let committed = store.commit_page(change).await?;
        let next = edit.filter(|target| *target != "missing");
        let expected: Vec<_> = next
            .into_iter()
            .map(|target| (B.to_owned(), target.to_owned()))
            .collect();
        let actual = endpoints(pool).await?;
        let inserted = u64::from(prior != next && next.is_some());
        if actual != expected || committed.stats.edges_changed != inserted {
            return Err(format!("step {step} expected {expected:?} and {inserted} insertions, got {actual:?} and {:?}", committed.stats).into());
        }
        let actual_targets: BTreeSet<_> = projection_keys(store)
            .await?
            .into_iter()
            .filter(|key| key.account.as_str() == B)
            .map(|key| key.id.as_str().to_owned())
            .collect();
        let expected_targets: BTreeSet<_> = prior
            .into_iter()
            .chain(next)
            .filter(|_| prior != next)
            .map(str::to_owned)
            .collect();
        if actual_targets != expected_targets {
            return Err(format!("step {step} expected target publications {expected_targets:?}, got {actual_targets:?}").into());
        }
        acknowledge(store).await?;
        prior = next;
    }
    Ok(())
}

async fn unlinked(store: &PgStore, sweep: &str) -> TestResult<PageCommit> {
    page(
        store,
        sweep,
        A,
        vec![observation(A, "source", "unlinked")?],
        &[],
        true,
    )
    .await
}

async fn acknowledge(store: &PgStore) -> TestResult {
    let mut acks = Vec::new();
    for row in store.drain_projection(16).await? {
        acks.push(ProjectionAck::new(
            row.key.ok_or("missing key")?,
            row.revision,
        )?);
    }
    store.ack_projection_batch(&acks).await?;
    Ok(())
}
