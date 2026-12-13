use super::*;
use crate::inventory::work::transitions::put_text;
use inventory_core::inventory::AccountId;

#[derive(Clone, Copy)]
pub(super) enum SeedMode {
    FreshWithoutHistory,
    Historical,
    ChildAdmission,
    ExistingSeedRetry,
}

pub(super) async fn classify(
    tx: &mut Transaction<'_, Postgres>,
    account: &AccountId,
) -> Result<SeedMode, StoreError> {
    // Every canonical key starts with the length-prefixed account. Seek to
    // its lower bound on scope_outcomes_complete and inspect just that key.
    // The lease fence keeps this result valid across all root batches.
    let mut prefix = Vec::with_capacity(16);
    put_text(&mut prefix, account.as_str())?;
    let has_history: bool = sqlx::query_scalar(
        "SELECT COALESCE((SELECT substring(scope_key FOR octet_length($1::bytea))=$1
          FROM inventory.scope_outcomes WHERE scope_key >= $1
          ORDER BY scope_key LIMIT 1),false)",
    )
    .bind(prefix)
    .fetch_one(&mut **tx)
    .await?;
    Ok(if has_history {
        SeedMode::Historical
    } else {
        SeedMode::FreshWithoutHistory
    })
}

pub(super) fn validate(
    store: &PgStore,
    works: &[WorkSpec],
    first: &WorkSpec,
) -> Result<(), StoreError> {
    for work in works {
        work.validate_context()?;
        if work.sweep() != first.sweep() || work.scope().account() != first.scope().account() {
            return Err(StoreError::Invalid(
                "batch work items must share one sweep and account",
            ));
        }
        if !store.registry.allows(work.scope()) {
            return Err(StoreError::Invalid(
                "work scope is not in immutable catalog",
            ));
        }
    }
    Ok(())
}

pub(super) async fn require_existing(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    works: &[WorkSpec],
) -> Result<(), StoreError> {
    let scopes = scope_keys(works)?;
    let missing: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM UNNEST($2::bytea[]) AS incoming(scope_key) \
         WHERE NOT EXISTS (SELECT 1 FROM inventory.work_queue w \
         WHERE w.sweep_id=$1 AND w.scope_key=incoming.scope_key))",
    )
    .bind(sweep.as_str())
    .bind(&scopes)
    .fetch_one(&mut **tx)
    .await?;
    if missing {
        return Err(StoreError::Invalid("completed sweep cannot admit new work"));
    }
    Ok(())
}

fn scope_keys(works: &[WorkSpec]) -> Result<Vec<Vec<u8>>, StoreError> {
    works
        .iter()
        .map(|work| encode_scope(work.scope()))
        .collect()
}

pub(in crate::inventory::postgres) async fn insert(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    works: &[WorkSpec],
    observed_at: i64,
    inherit_completion: bool,
) -> Result<(), StoreError> {
    let mode = if inherit_completion {
        SeedMode::Historical
    } else {
        SeedMode::ChildAdmission
    };
    insert_mode(tx, sweep, works, observed_at, mode).await
}

pub(super) async fn insert_mode(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    works: &[WorkSpec],
    observed_at: i64,
    mode: SeedMode,
) -> Result<(), StoreError> {
    let scopes = scope_keys(works)?;
    let tokens: Vec<_> = works.iter().map(|work| work.token.as_deref()).collect();
    let bindings: Vec<_> = works.iter().map(|work| work.bindings.as_slice()).collect();
    let contexts: Vec<_> = works.iter().map(|work| work.context.as_slice()).collect();
    let unavailable: Vec<_> = works.iter().map(WorkSpec::is_region_unavailable).collect();
    let priorities: Vec<_> = works.iter().map(WorkSpec::early_start).collect();
    let authority_keys: Vec<_> = works
        .iter()
        .map(|work| {
            if work.scope().parent().is_some() || work.scope().context().is_some() {
                crate::inventory::work::ownership_scope_bytes(work.scope(), &work.bindings)
            } else {
                Ok(Vec::new())
            }
        })
        .collect::<Result<_, _>>()?;
    let sql = match mode {
        SeedMode::Historical => HISTORICAL,
        SeedMode::FreshWithoutHistory | SeedMode::ChildAdmission => WITHOUT_HISTORY,
        SeedMode::ExistingSeedRetry => {
            return Err(StoreError::Invalid("completed sweep cannot admit new work"));
        }
    };
    sqlx::query(sql)
        .bind(sweep.as_str())
        .bind(&scopes)
        .bind(&authority_keys)
        .bind(&tokens)
        .bind(&bindings)
        .bind(&contexts)
        .bind(&unavailable)
        .bind(observed_at)
        .bind(WorkSpec::REGION_UNAVAILABLE_DETAIL)
        .bind(&priorities)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

// Keep the fresh query free of any historical subplan while sharing the
// ordinality and exclusion handling with the historical insert.
macro_rules! seed_query {
    ($history:literal, $last_complete:literal, $early_start:literal) => {
        concat!(
            "WITH inserted AS (
             INSERT INTO work_queue(sweep_id,scope_key,authority_key,token,bindings,context,state,generation,lease_until,last_complete,early_start)
             SELECT $1,k,a,t,b,c,CASE WHEN unavailable THEN 2 ELSE 0 END,0,0,",
            $last_complete,
            ",",
            $early_start,
            " FROM UNNEST($2::bytea[],$3::bytea[],$4::bytea[],$5::bytea[],$6::bytea[],$7::bool[],$10::bool[])
                 WITH ORDINALITY AS u(k,a,t,b,c,unavailable,priority,ordinal)",
            $history,
            "
             ORDER BY ordinal
             ON CONFLICT DO NOTHING RETURNING scope_key,state
         )
         INSERT INTO scope_outcomes(sweep_id,scope_key,outcome,observed_at,detail)
         SELECT $1,scope_key,'unobserved',$8,$9 FROM inserted WHERE state=2
         ON CONFLICT DO NOTHING"
        )
    };
}

const WITHOUT_HISTORY: &str = seed_query!("", "-1", "priority");
const HISTORICAL: &str = seed_query!(
    "LEFT JOIN LATERAL (
             SELECT MAX(observed_at) AS observed FROM scope_outcomes
             WHERE NOT unavailable AND scope_key=k AND outcome='complete'
         ) history ON true",
    "CASE WHEN NOT unavailable THEN COALESCE(history.observed,-1) ELSE -1 END",
    "priority AND history.observed IS NULL"
);

#[cfg(test)]
#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn only_history_in_the_target_account_selects_the_historical_seed()
-> Result<(), Box<dyn std::error::Error>> {
    use inventory_harness::postgres::{TestDatabase, admin_url};
    use sqlx::{Connection, PgConnection};
    let database = TestDatabase::create(&admin_url()?).await?;
    let result = async {
        let mut connection = PgConnection::connect(database.url()).await?;
        let mut tx = connection.begin().await?;
        sqlx::raw_sql(
            "CREATE SCHEMA inventory;
             CREATE TABLE inventory.scope_outcomes(scope_key bytea PRIMARY KEY);
             INSERT INTO inventory.scope_outcomes VALUES
               (int4send(12)||convert_to('123456789011','UTF8')||int4send(0)),
               (int4send(12)||convert_to('123456789013','UTF8')||int4send(0))",
        )
        .execute(&mut *tx)
        .await?;
        for (id, has_history) in [
            ("123456789010", false),
            ("123456789011", true),
            ("123456789012", false),
            ("123456789013", true),
            ("123456789014", false),
        ] {
            let mode = classify(&mut tx, &AccountId::parse(id)?).await?;
            assert_eq!(matches!(mode, SeedMode::Historical), has_history);
        }
        tx.rollback().await?;
        Ok::<_, Box<dyn std::error::Error>>(())
    }
    .await;
    database.finish().await?;
    result
}
