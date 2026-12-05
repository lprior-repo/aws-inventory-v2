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
    // Every canonical scope starts with this account prefix; 0xff sorts after
    // the next length-prefixed field. The existing scope-key index serves both
    // account bounds and the keyset cursor without scanning other accounts.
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
        // Expose the seek after a full page. Short histories retain their
        // existing generic plan; the loop still runs until an empty page.
        query = if rows.len() == PAGE_SIZE {
            CONTINUATION
        } else {
            HISTORY
        };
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
