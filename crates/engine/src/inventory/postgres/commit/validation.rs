use crate::inventory::work::transitions::encode_scope;
use crate::inventory::{PageCommit, StoreError};
use sqlx::{Postgres, Transaction};

pub(super) use crate::inventory::page_admission::validate_page as page;

const LEASE: &str = "SELECT state IN(1,2) AND generation=$3 AND authority_generation=generation AND lease_until>$4 AND token IS NOT DISTINCT FROM $5 FROM work_queue WHERE sweep_id=$1 AND scope_key=$2 FOR UPDATE";

pub(super) async fn lease(
    tx: &mut Transaction<'_, Postgres>,
    page: &PageCommit,
) -> Result<(), StoreError> {
    let valid: Option<bool> = sqlx::query_scalar(LEASE)
        .bind(page.lease.sweep().as_str())
        .bind(encode_scope(page.lease.scope())?)
        .bind(page.lease.generation())
        .bind(page.observed_at_ms)
        .bind(page.lease.token())
        .fetch_optional(&mut **tx)
        .await?;
    if valid != Some(true) {
        return Err(StoreError::StaleLease);
    }
    Ok(())
}
