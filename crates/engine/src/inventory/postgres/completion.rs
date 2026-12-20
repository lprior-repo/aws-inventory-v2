mod authorities;
mod deletion;
mod facets;
mod retained_history;
mod success;
mod unobserved;

pub(in crate::inventory::postgres) use retained_history::{
    record_legacy_plan_start, record_plan_start, record_terminal, validate_legacy_plan_start,
    validate_plan_start,
};

use super::{PgStore, outbox};
use crate::inventory::{ChangeStats, StoreError, SweepId};
use inventory_core::inventory::AccountId;
use sqlx::{Postgres, Transaction};

/// Called with the lifecycle lock after seeding exclusions. No scope in a
/// never-claimed terminal queue has retirement authority.
pub(super) async fn excluded_roots(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    account: &AccountId,
    at: i64,
) -> Result<(), StoreError> {
    let unstarted: bool = sqlx::query_scalar(
        "SELECT NOT EXISTS(SELECT 1 FROM work_queue WHERE sweep_id=$1 AND (state<>2 OR generation<>0))",
    )
    .bind(sweep.as_str())
    .fetch_one(&mut **tx)
    .await?;
    if unstarted {
        unobserved::record(tx, sweep, account).await?;
        success::record(tx, sweep, at).await?;
        retained_history::record_terminal(tx, sweep, at).await?;
    }
    Ok(())
}

pub(super) async fn drain(
    store: &PgStore,
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    account: &AccountId,
    at: i64,
    pending: &mut outbox::Pending,
) -> Result<ChangeStats, StoreError> {
    if has_pending_work(tx, sweep).await? {
        return Ok(ChangeStats::default());
    }
    unobserved::record(tx, sweep, account).await?;
    let successful = success::record(tx, sweep, at).await?;
    retained_history::record_terminal(tx, sweep, at).await?;
    if !successful {
        return Ok(ChangeStats::default());
    }
    let roster = authorities::stage(tx, sweep).await?;
    if !roster.permits_retirement() {
        // The staging tables live to commit; a grouped transaction may drain
        // another completed sweep and must be able to stage again.
        sqlx::query("DROP TABLE inventory_complete_authorities,inventory_authority_lookup")
            .execute(&mut **tx)
            .await?;
        return Ok(ChangeStats::default());
    }
    authorities::misses(tx, &roster, sweep).await?;
    authorities::member_misses(tx, &roster, sweep).await?;
    scope_member_deletion(tx, sweep, account, at).await?;
    if !deletion::stage(tx, sweep, account, &roster).await? {
        sqlx::query("DROP TABLE inventory_complete_authorities,inventory_authority_lookup,inventory_retire_keys,inventory_retire_sources")
            .execute(&mut **tx).await?;
        return Ok(ChangeStats::default());
    }
    let mut stats = facets::retire(store, tx, at).await?;
    stats.resources_deleted = deletion::remove(store, tx).await?;
    stats.edges_changed = deletion::project(store, tx, pending).await?;
    sqlx::query("DROP TABLE inventory_complete_authorities,inventory_authority_lookup,inventory_retire_keys,inventory_retire_sources,inventory_retire_projection")
        .execute(&mut **tx).await?;
    Ok(stats)
}

async fn scope_member_deletion(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    account: &AccountId,
    at: i64,
) -> Result<(), StoreError> {
    // The DELETE and the live-member read share a snapshot. Their miss counts
    // are disjoint, so a child with another live member keeps its resources.
    // Only look for live alternatives among child scopes we actually removed.
    sqlx::query(
        "WITH removed AS (\
         DELETE FROM inventory.scope_members WHERE account=$3 AND missing_complete>=2 AND completed_sweep=$1 \
         RETURNING child_scope), vanished AS (\
         SELECT child_scope FROM removed \
         EXCEPT SELECT child_scope FROM inventory.scope_members WHERE account=$3 AND missing_complete<2 \
         AND child_scope IN (SELECT child_scope FROM removed)\
         ) UPDATE inventory.resource_scopes rs \
         SET missing_complete=2,completed_sweep=$1,last_seen=$2 FROM vanished \
         WHERE rs.account=$3 AND rs.scope_key=vanished.child_scope AND rs.missing_complete<2 AND rs.observed_sweep<>$1",
    )
    .bind(sweep.as_str())
    .bind(at)
    .bind(account.as_str())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn has_pending_work(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
) -> Result<bool, StoreError> {
    Ok(
        sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM work_queue WHERE sweep_id=$1 AND state<>2)",
        )
        .bind(sweep.as_str())
        .fetch_one(&mut **tx)
        .await?,
    )
}

pub(super) fn add(stats: &mut ChangeStats, other: ChangeStats) -> Result<(), StoreError> {
    for (current, added) in [
        (&mut stats.resources_inserted, other.resources_inserted),
        (&mut stats.resources_changed, other.resources_changed),
        (&mut stats.resources_deleted, other.resources_deleted),
        (&mut stats.edges_changed, other.edges_changed),
    ] {
        *current = current
            .checked_add(added)
            .ok_or(StoreError::Invalid("completion count overflow"))?;
    }
    Ok(())
}
