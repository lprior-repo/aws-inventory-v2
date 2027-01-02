use super::{PgStore, Postgres, StoreError, SweepId, Transaction, WorkSpec, encode_scope};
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

pub(super) async fn validate_terminal_history(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    works: &[WorkSpec],
) -> Result<(), StoreError> {
    let scopes = scope_keys(works)?;
    let is_terminal: Option<bool> =
        sqlx::query_scalar("SELECT terminalized FROM inventory.retained_sweeps WHERE sweep_id=$1")
            .bind(sweep.as_str())
            .fetch_optional(&mut **tx)
            .await?;

    if is_terminal != Some(true) {
        return Ok(());
    }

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
        return Err(StoreError::Invalid(
            "terminal retained history cannot admit new roots",
        ));
    }
    Ok(())
}

fn scope_keys(works: &[WorkSpec]) -> Result<Vec<Vec<u8>>, StoreError> {
    works
        .iter()
        .map(|work| encode_scope(work.scope()).map_err(StoreError::from))
        .collect()
}

#[cfg(any(test, feature = "memory-shadow"))]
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

pub(in crate::inventory::postgres) async fn insert_admitted(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    works: &[WorkSpec],
    observed_at: i64,
    admitting_scope: Vec<u8>,
) -> Result<(), StoreError> {
    insert_mode_admitted(
        tx,
        sweep,
        works,
        observed_at,
        (SeedMode::ChildAdmission, Some(admitting_scope)),
    )
    .await
}

pub(super) async fn insert_mode(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    works: &[WorkSpec],
    observed_at: i64,
    mode: SeedMode,
) -> Result<(), StoreError> {
    insert_mode_admitted(tx, sweep, works, observed_at, (mode, None)).await
}

async fn insert_mode_admitted(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    works: &[WorkSpec],
    observed_at: i64,
    (mode, admitting_scope): (SeedMode, Option<Vec<u8>>),
) -> Result<(), StoreError> {
    let params = SeedParameters::new(works, mode, admitting_scope.as_deref())?;
    sqlx::query(params.sql)
        .bind(sweep.as_str())
        .bind(&params.scopes)
        .bind(&params.authority_keys)
        .bind(&params.tokens)
        .bind(&params.bindings)
        .bind(&params.contexts)
        .bind(&params.unavailable)
        .bind(observed_at)
        .bind(WorkSpec::REGION_UNAVAILABLE_DETAIL)
        .bind(&params.priorities)
        .bind(&params.admitted_scopes)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

struct SeedParameters<'a> {
    sql: &'static str,
    scopes: Vec<Vec<u8>>,
    authority_keys: Vec<Vec<u8>>,
    tokens: Vec<Option<&'a [u8]>>,
    bindings: Vec<&'a [u8]>,
    contexts: Vec<&'a [u8]>,
    unavailable: Vec<bool>,
    priorities: Vec<bool>,
    admitted_scopes: Vec<Option<&'a [u8]>>,
}

impl<'a> SeedParameters<'a> {
    fn new(
        works: &'a [WorkSpec],
        mode: SeedMode,
        admitting_scope: Option<&'a [u8]>,
    ) -> Result<Self, StoreError> {
        let scopes = scope_keys(works)?;
        let tokens: Vec<_> = works.iter().map(|work| work.token.as_deref()).collect();
        let bindings: Vec<_> = works.iter().map(|work| work.bindings.as_slice()).collect();
        let contexts: Vec<_> = works.iter().map(|work| work.context.as_ref()).collect();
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
        let admitted_scopes = vec![admitting_scope; works.len()];
        Ok(Self {
            sql,
            scopes,
            authority_keys,
            tokens,
            bindings,
            contexts,
            unavailable,
            priorities,
            admitted_scopes,
        })
    }
}

// Keep the fresh query free of any historical subplan while sharing the
// ordinality and exclusion handling with the historical insert.
macro_rules! seed_query {
    ($history:literal, $last_complete:literal, $early_start:literal) => {
        concat!(
            "WITH inserted AS (
             INSERT INTO work_queue(sweep_id,scope_key,authority_key,token,bindings,context,state,generation,lease_until,last_complete,early_start,admitted_by_scope,planned_root_scope_key)
             SELECT $1,k,a,t,b,c,CASE WHEN unavailable THEN 2 ELSE 0 END,0,0,",
            $last_complete,
            ",",
            $early_start,
            ",admitted,CASE WHEN EXISTS(SELECT 1 FROM inventory.sweep_plans p \
                 WHERE p.sweep_id=$1 AND p.selection_mode='full' AND p.plan_complete \
                   AND p.planned_count=(SELECT count(*) FROM inventory.sweep_plan_scopes s WHERE s.sweep_id=$1)) THEN \
                   CASE WHEN EXISTS(SELECT 1 FROM inventory.sweep_plan_scopes s WHERE s.sweep_id=$1 AND s.scope_key=k) THEN k \
                     ELSE COALESCE( \
                       (SELECT s.scope_key FROM inventory.sweep_plan_scopes s WHERE s.sweep_id=$1 AND s.scope_key=admitted), \
                       (SELECT parent.planned_root_scope_key FROM inventory.work_queue parent \
                         JOIN inventory.sweep_plan_scopes root ON root.sweep_id=parent.sweep_id AND root.scope_key=parent.planned_root_scope_key \
                         WHERE parent.sweep_id=$1 AND parent.scope_key=admitted AND parent.planned_root_scope_key IS NOT NULL)) END \
                 ELSE NULL END \
              FROM UNNEST($2::bytea[],$3::bytea[],$4::bytea[],$5::bytea[],$6::bytea[],$7::bool[],$10::bool[],$11::bytea[])
                  WITH ORDINALITY AS u(k,a,t,b,c,unavailable,priority,admitted,ordinal)",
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

#[cfg(test)]
#[test]
fn seed_parameters_keep_ordinality_and_exclude_completed_sweeps() {
    use inventory_core::inventory::{OperationId, Region, ScopeKey, ServiceId};
    fn root(operation: &str, token: Option<Vec<u8>>) -> Result<WorkSpec, StoreError> {
        let scope = ScopeKey::new(
            AccountId::parse("123456789012")?,
            Region::Global,
            ServiceId::parse("example")?,
            OperationId::parse(operation)?,
            None,
        )?;
        WorkSpec::new(SweepId::new("seed".into())?, scope, token, vec![])
    }
    let mut first = root("ListOne", Some(vec![7])).unwrap_or_else(|_| unreachable!());
    first.prioritize_cold_start();
    let mut second = root("ListTwo", None).unwrap_or_else(|_| unreachable!());
    second.mark_region_unavailable();
    let works = [first, second];
    let parent = Some(b"parent".as_slice());
    let params = SeedParameters::new(&works, SeedMode::ChildAdmission, parent)
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(params.sql, WITHOUT_HISTORY);
    assert_eq!(params.tokens, [Some([7].as_slice()), None]);
    assert_eq!(params.admitted_scopes, [parent, parent]);
    assert_eq!(params.priorities, [true, false]);
    assert_eq!(params.unavailable, [false, true]);
    assert!(
        matches!(SeedParameters::new(&works, SeedMode::Historical, None), Ok(batch) if batch.sql == HISTORICAL)
    );
    assert!(SeedParameters::new(&works, SeedMode::ExistingSeedRetry, None).is_err());
}
