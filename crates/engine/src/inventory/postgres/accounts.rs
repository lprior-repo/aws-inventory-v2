//! Account identity is already the first field of a canonical scope key.
//!
//! The four-byte big-endian length and twelve ASCII digits are stable parts of
//! that encoding. Queries use the same expression as the partial account index;
//! they never decode every queued scope into Rust just to discover its owner.

use crate::inventory::{StoreError, SweepId};
use inventory_core::inventory::AccountId;
use sqlx::{Postgres, Row, Transaction};

pub(super) async fn active(
    tx: &mut Transaction<'_, Postgres>,
    account: &AccountId,
    expected: Option<&SweepId>,
) -> Result<Option<SweepId>, StoreError> {
    let rows: Vec<String> = sqlx::query_scalar(
        "WITH first AS MATERIALIZED (\
         SELECT sweep_id FROM inventory.work_queue \
         WHERE state IN(0,1) AND substring(scope_key FROM 5 FOR 12)=$1 \
         ORDER BY sweep_id LIMIT 1) \
         SELECT sweep_id FROM first UNION ALL \
         SELECT other.sweep_id FROM first f CROSS JOIN LATERAL (\
         SELECT sweep_id FROM inventory.work_queue \
         WHERE state IN(0,1) AND substring(scope_key FROM 5 FOR 12)=$1 AND sweep_id>f.sweep_id \
         ORDER BY sweep_id LIMIT 1) other",
    )
    .bind(account.as_str().as_bytes())
    .fetch_all(&mut **tx)
    .await?;
    unique_active_sweep(rows, expected)
}

pub(super) fn unique_active_sweep(
    rows: Vec<String>,
    expected: Option<&SweepId>,
) -> Result<Option<SweepId>, StoreError> {
    if rows.len() > 1 {
        return Err(StoreError::MultipleActiveSweeps);
    }
    let active = rows.into_iter().next().map(SweepId::new).transpose()?;
    if expected
        .zip(active.as_ref())
        .is_some_and(|(want, have)| want != have)
    {
        return Err(StoreError::ActiveSweepConflict);
    }
    Ok(active)
}

/// A sweep identifier is permanently associated with its first admitted account,
/// including queues written before a manifest was published.
pub(super) async fn validate(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    expected: &AccountId,
    require_manifest: bool,
) -> Result<(), StoreError> {
    checked_identity(tx, sweep, expected, require_manifest).await?;
    Ok(())
}

/// Ownership can change only when a missing manifest is supplied for an
/// already queued sweep. Normal creation needs no extra query or notification.
pub(super) async fn awaiting_manifest(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    expected: &AccountId,
) -> Result<bool, StoreError> {
    let identity = checked_identity(tx, sweep, expected, false).await?;
    Ok(identity.owner.is_some() && identity.manifest.is_none())
}

pub(super) async fn seed_state(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    expected: &AccountId,
    require_manifest: bool,
) -> Result<bool, StoreError> {
    Ok(checked_identity(tx, sweep, expected, require_manifest)
        .await?
        .completed)
}

async fn checked_identity(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    expected: &AccountId,
    require_manifest: bool,
) -> Result<Identity, StoreError> {
    let identity = identity(tx, sweep).await?;
    if require_manifest && identity.manifest.is_none() {
        return Err(StoreError::AccountMismatch(expected.clone(), None));
    }
    if identity
        .owner
        .as_ref()
        .is_some_and(|owner| owner != expected)
    {
        return Err(StoreError::AccountMismatch(
            expected.clone(),
            identity.owner,
        ));
    }
    Ok(identity)
}

struct Identity {
    owner: Option<AccountId>,
    manifest: Option<AccountId>,
    completed: bool,
}

/// The first and last scope delimit all account prefixes in a canonical sweep.
/// Two primary-key seeks detect mixed legacy accounts without rescanning every
/// work row on every claim. Both boundary scopes are fully decoded and checked.
async fn identity(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
) -> Result<Identity, StoreError> {
    let row = sqlx::query(
        "SELECT \
         (SELECT scope_key FROM inventory.work_queue WHERE sweep_id=$1 ORDER BY scope_key LIMIT 1) AS first, \
         (SELECT scope_key FROM inventory.work_queue WHERE sweep_id=$1 ORDER BY scope_key DESC LIMIT 1) AS last, \
         manifest.account AS manifest, COALESCE(manifest.completed=1,FALSE) AS completed \
         FROM (VALUES (1)) AS anchor(n) \
         LEFT JOIN inventory.sweeps manifest ON manifest.sweep_id=$1",
    )
    .bind(sweep.as_str())
    .fetch_one(&mut **tx)
    .await?;
    identity_from_scopes(
        row.try_get("first")?,
        row.try_get("last")?,
        row.try_get("manifest")?,
        row.try_get("completed")?,
    )
}

fn identity_from_scopes(
    first_scope: Option<&[u8]>,
    last_scope: Option<&[u8]>,
    manifest_account: Option<&str>,
    completed: bool,
) -> Result<Identity, StoreError> {
    let manifest = manifest_account.map(AccountId::parse).transpose()?;
    let first = scope_account(first_scope)?;
    let last = scope_account(last_scope)?;
    let owner = manifest.as_ref().or(first.as_ref()).cloned();
    for actual in [first, last].into_iter().flatten() {
        if let Some(expected) = &owner
            && expected != &actual
        {
            return Err(StoreError::AccountMismatch(expected.clone(), Some(actual)));
        }
    }
    Ok(Identity {
        owner,
        manifest,
        completed,
    })
}

pub(super) fn validate_claim_snapshot(
    first_scope: Option<&[u8]>,
    last_scope: Option<&[u8]>,
    manifest_account: Option<&str>,
    active_sweeps: Vec<String>,
    expected: &SweepId,
) -> Result<(), StoreError> {
    let identity = identity_from_scopes(first_scope, last_scope, manifest_account, false)?;
    if identity.owner.is_some() {
        unique_active_sweep(active_sweeps, Some(expected))?;
    }
    Ok(())
}

fn scope_account(bytes: Option<&[u8]>) -> Result<Option<AccountId>, StoreError> {
    bytes
        .map(crate::inventory::work::transitions::decode_scope)
        .transpose()
        .map(|scope| scope.map(|scope| scope.account().clone()))
}
