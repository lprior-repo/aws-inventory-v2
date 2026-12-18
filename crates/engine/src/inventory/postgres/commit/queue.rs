pub(super) mod continuation;
mod terminal;

pub(super) use terminal::advance_pages;
pub(super) use terminal::{advance_empty, advance_terminal_run};

use super::super::work::seed;
use crate::inventory::work::transitions::encode_scope;
use crate::inventory::{PageCommit, StoreError};
use sqlx::{Postgres, Transaction};

const ADVANCE: &str = "WITH inserted AS (INSERT INTO work_tokens(sweep_id,scope_key,digest) SELECT $1,$2,$3 WHERE $3::bytea IS NOT NULL ON CONFLICT DO NOTHING RETURNING 1), decision AS MATERIALIZED(SELECT $3::bytea IS NOT NULL AND NOT EXISTS(SELECT 1 FROM inserted) AS repeated), outcome AS (INSERT INTO scope_outcomes(sweep_id,scope_key,outcome,observed_at) SELECT $1,$2,CASE WHEN repeated THEN 'partial' ELSE 'complete' END,$6 FROM decision WHERE repeated OR $5 ON CONFLICT(sweep_id,scope_key) DO UPDATE SET outcome=EXCLUDED.outcome,observed_at=EXCLUDED.observed_at,detail=NULL), updated AS (UPDATE work_queue SET state=CASE WHEN repeated OR $5 THEN 2 WHEN $8::bigint IS NULL THEN 0 ELSE 1 END,token=CASE WHEN repeated OR $5 THEN NULL ELSE $4::bytea END,lease_until=CASE WHEN repeated OR $5 OR $8::bigint IS NULL THEN 0 ELSE GREATEST(work_queue.lease_until+1,$8::bigint) END FROM decision WHERE sweep_id=$1 AND scope_key=$2 AND generation=$7 RETURNING decision.repeated, CASE WHEN work_queue.state=1 THEN work_queue.lease_until ELSE NULL END AS kept_until) SELECT repeated, kept_until FROM updated";

fn advance_error(error: sqlx::Error) -> StoreError {
    if error
        .as_database_error()
        .and_then(|db| db.code())
        .as_deref()
        == Some("22003")
    {
        StoreError::Invalid("lease interval overflow")
    } else {
        error.into()
    }
}

pub(super) async fn advance(
    tx: &mut Transaction<'_, Postgres>,
    page: &PageCommit,
    keep_until: Option<i64>,
) -> Result<(bool, Option<i64>), StoreError> {
    let scope = encode_scope(page.lease.scope())?;
    sqlx::query_as(ADVANCE)
        .bind(page.lease.sweep().as_str())
        .bind(scope)
        .bind(
            page.continuation_digest
                .as_ref()
                .map(|digest| digest.as_slice()),
        )
        .bind(page.next_token.as_deref())
        .bind(page.done)
        .bind(page.observed_at_ms)
        .bind(page.lease.generation())
        .bind(keep_until)
        .fetch_one(&mut **tx)
        .await
        .map_err(advance_error)
}

pub(super) async fn children(
    tx: &mut Transaction<'_, Postgres>,
    page: &PageCommit,
    parent_scope: &[u8],
    expected_children: Option<&[Vec<u8>]>,
) -> Result<(), StoreError> {
    if let Some(expected_children) = expected_children {
        sqlx::query("INSERT INTO inventory.child_scope_expectation_runs(sweep_id,parent_scope,complete) VALUES ($1,$2,false) ON CONFLICT DO NOTHING")
            .bind(page.lease.sweep().as_str())
            .bind(parent_scope)
            .execute(&mut **tx)
            .await?;
        if page.lease.token().is_none() {
            sqlx::query("UPDATE inventory.child_scope_expectation_runs SET complete=false WHERE sweep_id=$1 AND parent_scope=$2")
                .bind(page.lease.sweep().as_str())
                .bind(parent_scope)
                .execute(&mut **tx)
                .await?;
            sqlx::query("DELETE FROM inventory.child_scope_expectations WHERE sweep_id=$1 AND parent_scope=$2")
                .bind(page.lease.sweep().as_str())
                .bind(parent_scope)
                .execute(&mut **tx)
                .await?;
        }
        for child_scope in expected_children {
            sqlx::query("INSERT INTO inventory.child_scope_expectations(sweep_id,parent_scope,child_scope) VALUES ($1,$2,$3) ON CONFLICT DO NOTHING")
                .bind(page.lease.sweep().as_str())
                .bind(parent_scope)
                .bind(child_scope)
                .execute(&mut **tx)
                .await?;
        }
    }
    if !page.children.is_empty() {
        seed::insert_from_parent(
            tx,
            page.lease.sweep(),
            &page.children,
            page.observed_at_ms,
            parent_scope,
        )
        .await?;
    }
    if page.done && expected_children.is_some() {
        sqlx::query("UPDATE inventory.child_scope_expectation_runs SET complete=true WHERE sweep_id=$1 AND parent_scope=$2")
            .bind(page.lease.sweep().as_str())
            .bind(parent_scope)
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}
