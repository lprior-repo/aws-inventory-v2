use super::lease_expiry::lease_is_live;
use super::{FleetLease, FleetOwner, state, types};
use crate::inventory::StoreError;
use crate::inventory::postgres::{PgStore, accounts, lease};
use inventory_core::inventory::AccountId;

impl PgStore {
    /// Acquire one account coordinator, or return `None` while another owner is
    /// live. Repeating the same live owner and contract recovers the original
    /// fence without extending its expiry; call `renew_fleet` to extend it.
    pub async fn claim_fleet(
        &self,
        account: &AccountId,
        owner: &FleetOwner,
        contract_hash: &[u8; 32],
        lease_ms: i64,
    ) -> Result<Option<FleetLease>, StoreError> {
        types::interval(lease_ms)?;
        let mut tx = self.pool.begin().await?;
        lease::lock(&mut tx).await?;
        let state = state::lock(&mut tx, account).await?;
        let active = accounts::active(&mut tx, account, None).await?.is_some();
        let result = decide(account, owner, contract_hash, lease_ms, &state, active)?;
        if let Some(ref acquired) = result
            && state.current.as_ref() != Some(acquired)
        {
            state::write(&mut tx, acquired).await?;
        }
        tx.commit().await?;
        Ok(result)
    }

    /// Renew only a live matching owner and epoch. Existing wrappers remain
    /// authorized because each operation reads the persisted deadline.
    pub async fn renew_fleet(
        &self,
        lease: &FleetLease,
        lease_ms: i64,
    ) -> Result<FleetLease, StoreError> {
        renew(&self.pool, lease, lease_ms).await
    }

    /// Release conditionally on owner and epoch, retaining the contract for any
    /// pending work. Repeating a successful release is idempotent until takeover.
    pub async fn release_fleet(&self, lease: &FleetLease) -> Result<(), StoreError> {
        let mut tx = self.pool.begin().await?;
        let state = state::lock(&mut tx, lease.account()).await?;
        let mut current = state.current.ok_or(StoreError::FleetLeaseLost)?;
        if !state::matches(&current, lease) {
            return Err(StoreError::FleetLeaseLost);
        }
        if current.lease_until_ms != 0 {
            current.lease_until_ms = 0;
            state::write(&mut tx, &current).await?;
        }
        tx.commit().await?;
        Ok(())
    }
}

/// Owned renewal capability for an independently polled coordinator heartbeat.
/// It shares the connection pool and immutable fence, not the store registry.
pub struct PgFleetRenewal {
    pool: sqlx::PgPool,
    lease: FleetLease,
}

impl PgFleetRenewal {
    pub async fn renew(&self, lease_ms: i64) -> Result<FleetLease, StoreError> {
        renew(&self.pool, &self.lease, lease_ms).await
    }
}

impl PgStore {
    pub fn fleet_renewal(&self, lease: &FleetLease) -> PgFleetRenewal {
        PgFleetRenewal {
            pool: self.pool.clone(),
            lease: lease.clone(),
        }
    }
}

async fn renew(
    pool: &sqlx::PgPool,
    lease: &FleetLease,
    lease_ms: i64,
) -> Result<FleetLease, StoreError> {
    types::interval(lease_ms)?;
    let mut tx = pool.begin().await?;
    let state = state::require(&mut tx, lease).await?;
    let mut renewed = state.current.ok_or(StoreError::FleetLeaseLost)?;
    renewed.lease_until_ms = renewed.lease_until_ms.max(deadline(state.now, lease_ms)?);
    state::write(&mut tx, &renewed).await?;
    tx.commit().await?;
    Ok(renewed)
}

fn decide(
    account: &AccountId,
    owner: &FleetOwner,
    contract_hash: &[u8; 32],
    lease_ms: i64,
    state: &state::State,
    active: bool,
) -> Result<Option<FleetLease>, StoreError> {
    if active
        && !state
            .current
            .as_ref()
            .is_some_and(|current| &current.contract_hash == contract_hash)
    {
        return Err(StoreError::FleetContractMismatch);
    }
    if let Some(current) = &state.current
        && lease_is_live(current.lease_until_ms, state.now)
    {
        if &current.owner != owner {
            return Ok(None);
        }
        if &current.contract_hash != contract_hash {
            return Err(StoreError::FleetContractMismatch);
        }
        return Ok(Some(current.clone()));
    }
    let previous = state.current.as_ref().map_or(0, |current| current.epoch);
    let epoch = previous
        .checked_add(1)
        .ok_or(StoreError::FleetLeaseEpochExhausted)?;
    Ok(Some(FleetLease {
        account: account.clone(),
        owner: owner.clone(),
        epoch,
        contract_hash: *contract_hash,
        lease_until_ms: deadline(state.now, lease_ms)?,
    }))
}

fn deadline(now: i64, lease_ms: i64) -> Result<i64, StoreError> {
    now.checked_add(lease_ms)
        .ok_or(StoreError::Invalid("fleet lease deadline overflow"))
}
