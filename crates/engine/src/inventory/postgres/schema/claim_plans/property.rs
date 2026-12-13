use super::{CLAIM, PgConnection, TestDatabase, TestResult, admin_url, shared};
use md5::{Digest, Md5};
use proptest::prelude::*;
use proptest::test_runner::TestRunner;
use sqlx::{Connection, Row};

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn claim_matches_unlocked_priority_prefix_for_generated_queues() -> TestResult {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let database = runtime.block_on(async { TestDatabase::create(&admin_url()?).await })?;
    let result = exercise(&runtime, database.url());
    runtime.block_on(database.finish())?;
    result
}

fn exercise(runtime: &tokio::runtime::Runtime, url: &str) -> TestResult {
    let mut worker = runtime.block_on(PgConnection::connect(url))?;
    let blocker = runtime.block_on(PgConnection::connect(url))?;
    runtime.block_on(async {
        let mut tx = worker.begin().await?;
        sqlx::query("CREATE SCHEMA inventory")
            .execute(&mut *tx)
            .await?;
        shared::create(&mut tx).await?;
        tx.commit().await?;
        sqlx::query("SET search_path=inventory")
            .execute(&mut worker)
            .await?;
        sqlx::query("SET lock_timeout='1s'")
            .execute(&mut worker)
            .await?;
        Ok::<_, Box<dyn std::error::Error + Send + Sync>>(())
    })?;

    // No expired leases forces the ready branch. Other cases mix expired,
    // active, done and ready rows with independently held row locks.
    let cases = (
        prop::collection::vec(
            (0_u8..4, any::<bool>(), any::<bool>(), any::<bool>()),
            1..48,
        ),
        1_u16..24,
        any::<bool>(),
    );
    let connections = std::cell::RefCell::new((worker, blocker));
    TestRunner::default().run(&cases, |(rows, limit, no_expiry)| {
        let mut pair = connections
            .try_borrow_mut()
            .map_err(|e| TestCaseError::fail(e.to_string()))?;
        let (worker, blocker) = &mut *pair;
        let (expected, actual) = runtime
            .block_on(compare(worker, blocker, &rows, limit, no_expiry))
            .map_err(|e| TestCaseError::fail(e.to_string()))?;
        prop_assert_eq!(actual, expected);
        Ok(())
    })?;
    Ok(())
}

async fn compare(
    worker: &mut PgConnection,
    blocker: &mut PgConnection,
    rows: &[(u8, bool, bool, bool)],
    limit: u16,
    no_expiry: bool,
) -> TestResult<(Vec<i64>, Vec<i64>)> {
    let mut expected = Vec::new();
    let mut locked = Vec::new();
    let mut states = Vec::new();
    let mut deadlines = Vec::new();
    let mut ages = Vec::new();
    let mut priorities = Vec::new();
    for (position, &(kind, held, cold, preferred)) in rows.iter().enumerate() {
        let rank = i64::try_from(position)?;
        let state = match kind {
            0 => 0_i64,
            1 | 2 => 1,
            _ => 2,
        };
        let expired = kind == 2 && !no_expiry;
        let age = if cold { -1 } else { rank };
        let early = cold && preferred;
        ages.push(age);
        priorities.push(early);
        let key = rank.to_be_bytes();
        if held {
            locked.push(key.to_vec());
        } else if state == 0 || expired {
            let digest: [u8; 16] = Md5::digest(key).into();
            expected.push((age, std::cmp::Reverse(early), digest, rank));
        }
        states.push(state);
        deadlines.push(if expired { 1_i64 } else { i64::MAX });
    }
    expected.sort_unstable();
    let mut expected: Vec<_> = expected
        .into_iter()
        .take(usize::from(limit))
        .map(|(_, _, _, rank)| rank)
        .collect();
    expected.sort_unstable();
    sqlx::query("DELETE FROM work_queue")
        .execute(&mut *worker)
        .await?;
    sqlx::query(
        "INSERT INTO work_queue(sweep_id,scope_key,bindings,state,generation,lease_until,last_complete,early_start)
         SELECT 'generated',int8send(ord-1),''::bytea,state,0,deadline,age,early
         FROM UNNEST($1::bigint[],$2::bigint[],$3::bigint[],$4::bool[]) WITH ORDINALITY r(state,deadline,age,early,ord)",
    ).bind(states).bind(deadlines).bind(ages).bind(priorities).execute(&mut *worker).await?;
    let mut lock = blocker.begin().await?;
    sqlx::query("SELECT scope_key FROM inventory.work_queue WHERE scope_key=ANY($1) FOR UPDATE")
        .bind(locked)
        .fetch_all(&mut *lock)
        .await?;
    let claimed = sqlx::query(CLAIM)
        .bind("generated")
        .bind(60_000_i64)
        .bind(i64::from(limit))
        .fetch_all(&mut *worker)
        .await?;
    lock.rollback().await?;
    let mut actual = Vec::new();
    for row in claimed {
        let key: Vec<u8> = row.try_get("scope_key")?;
        actual.push(i64::from_be_bytes(
            key.try_into().map_err(|_| "invalid test rank")?,
        ));
    }
    actual.sort_unstable();
    Ok((expected, actual))
}
