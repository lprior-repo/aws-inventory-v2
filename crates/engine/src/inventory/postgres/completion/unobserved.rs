use crate::inventory::work::persisted_scope;
use crate::inventory::{StoreError, SweepId};
use inventory_core::inventory::AccountId;
use sqlx::{Postgres, Row, Transaction, postgres::PgRow};

const PAGE_SIZE: usize = 1000;

macro_rules! history_query {
    ($cursor:literal) => {
        concat!(
            "SELECT o.scope_key,max(o.observed_at) AS last FROM scope_outcomes o WHERE o.sweep_id<>$1 AND o.outcome='complete' AND ",
            $cursor,
            " AND o.scope_key>=$3 AND o.scope_key<$4 AND NOT EXISTS(SELECT 1 FROM work_queue w WHERE w.sweep_id=$1 AND w.scope_key=o.scope_key) GROUP BY o.scope_key ORDER BY o.scope_key LIMIT 1000"
        )
    };
}
const HISTORY: &str = history_query!("($2::bytea IS NULL OR o.scope_key>$2)");
const CONTINUATION: &str = history_query!("o.scope_key>$2");

pub(super) async fn record(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    account: &AccountId,
) -> Result<(), StoreError> {
    let mut lower = Vec::with_capacity(16);
    crate::inventory::work::transitions::put_text(&mut lower, account.as_str())?;
    let mut upper = lower.clone();
    upper.push(u8::MAX);
    let mut after: Option<Vec<u8>> = None;
    let mut query = HISTORY;
    loop {
        let rows = sqlx::query(query)
            .bind(sweep.as_str())
            .bind(after.as_deref())
            .bind(&lower)
            .bind(&upper)
            .fetch_all(&mut **tx)
            .await?;
        if rows.is_empty() {
            break;
        }
        insert(tx, sweep, &rows).await?;
        if rows.len() < PAGE_SIZE {
            break;
        }
        query = CONTINUATION;
        after = rows
            .last()
            .map(|row| row.try_get("scope_key"))
            .transpose()?;
    }
    Ok(())
}

async fn insert(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    rows: &[PgRow],
) -> Result<(), StoreError> {
    let mut scopes = Vec::new();
    let mut times = Vec::new();
    for row in rows {
        let bytes: &[u8] = row.try_get("scope_key")?;
        if persisted_scope(bytes)?.parent().is_none() {
            scopes.push(bytes);
            times.push(row.try_get::<i64, _>("last")?);
        }
    }
    if !scopes.is_empty() {
        sqlx::query("INSERT INTO scope_outcomes(sweep_id,scope_key,outcome,observed_at) SELECT $1,s,'unobserved',t FROM UNNEST($2::bytea[],$3::bigint[]) u(s,t) ON CONFLICT(sweep_id,scope_key) DO UPDATE SET outcome='unobserved',observed_at=EXCLUDED.observed_at,detail=NULL")
            .bind(sweep.as_str()).bind(scopes).bind(times).execute(&mut **tx).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::inventory::{OperationId, Region, ScopeKey, ServiceId};
    use inventory_harness::postgres::{TestDatabase, admin_url};
    use sqlx::PgPool;

    type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

    #[tokio::test]
    #[ignore = "requires INVENTORY_POSTGRES_URL with preloaded pg_stat_statements"]
    async fn partial_final_history_page_is_processed_without_a_third_query() -> TestResult {
        let db = TestDatabase::create(&admin_url()?).await?;
        let pool = PgPool::connect(db.url()).await?;
        let result = check(&pool).await;
        pool.close().await;
        db.finish().await?;
        result
    }

    async fn check(pool: &PgPool) -> TestResult {
        let account = AccountId::parse("123456789012")?;
        let keys = (0..=PAGE_SIZE)
            .map(|index| {
                let scope = ScopeKey::new(
                    account.clone(),
                    Region::parse("us-east-1")?,
                    ServiceId::parse("example")?,
                    OperationId::parse(&format!("ListItems{index}"))?,
                    None,
                )?;
                Ok(crate::inventory::encode_scope_key(&scope)?)
            })
            .collect::<TestResult<Vec<_>>>()?;
        let mut tx = pool.begin().await?;
        sqlx::raw_sql(
            "CREATE EXTENSION pg_stat_statements;
             CREATE TEMP TABLE scope_outcomes(sweep_id text,scope_key bytea,observed_at bigint,
               outcome text,detail text,PRIMARY KEY(sweep_id,scope_key));
             CREATE TEMP TABLE work_queue(sweep_id text,scope_key bytea);",
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query("INSERT INTO scope_outcomes SELECT 'old',scope_key,1,'complete' FROM unnest($1::bytea[]) AS k(scope_key)")
            .bind(keys).execute(&mut *tx).await?;
        record(&mut tx, &SweepId::new("new".to_owned())?, &account).await?;
        let result: (i64,i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM scope_outcomes WHERE sweep_id='new' AND outcome='unobserved'),
                (SELECT sum(calls)::bigint FROM pg_stat_statements
                 WHERE dbid=(SELECT oid FROM pg_database WHERE datname=current_database())
                 AND query LIKE 'SELECT o.scope_key,max(o.observed_at)%')",
        ).fetch_one(&mut *tx).await?;
        assert_eq!(result, (1001, 2));
        tx.rollback().await?;
        Ok(())
    }
}
