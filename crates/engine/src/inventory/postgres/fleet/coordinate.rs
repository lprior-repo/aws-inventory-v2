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
        if let Some(current) = released(state.current, lease)? {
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
    let renewed = renewed_lease(state, lease_ms)?;
    state::write(&mut tx, &renewed).await?;
    tx.commit().await?;
    Ok(renewed)
}

fn released(
    current: Option<FleetLease>,
    expected: &FleetLease,
) -> Result<Option<FleetLease>, StoreError> {
    let mut current = current
        .filter(|lease| state::matches(lease, expected))
        .ok_or(StoreError::FleetLeaseLost)?;
    if current.lease_until_ms == 0 {
        return Ok(None);
    }
    current.lease_until_ms = 0;
    Ok(Some(current))
}

fn renewed_lease(state: state::State, lease_ms: i64) -> Result<FleetLease, StoreError> {
    let mut lease = state.current.ok_or(StoreError::FleetLeaseLost)?;
    lease.lease_until_ms = lease.lease_until_ms.max(deadline(state.now, lease_ms)?);
    Ok(lease)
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

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn lease(until: i64) -> FleetLease {
        FleetLease {
            account: AccountId::parse("123456789012").unwrap_or_else(|_| unreachable!()),
            owner: FleetOwner::parse("10000000-0000-0000-0000-000000000000")
                .unwrap_or_else(|_| unreachable!()),
            epoch: 7,
            contract_hash: [9; 32],
            lease_until_ms: until,
        }
    }

    #[test]
    fn release_is_idempotent_but_stale_epochs_are_rejected() {
        let expected = lease(100);
        let released_once = released(Some(lease(200)), &expected);
        assert!(matches!(&released_once, Ok(Some(current)) if current == &lease(0)));
        assert!(matches!(released(Some(lease(0)), &expected), Ok(None)));
        let mut stale = expected.clone();
        stale.epoch = 6;
        assert!(matches!(
            released(Some(expected), &stale),
            Err(StoreError::FleetLeaseLost)
        ));
    }

    #[test]
    fn renewal_checks_deadline_overflow_and_missing_owner() {
        let state = state::State {
            now: i64::MAX - 1,
            current: Some(lease(i64::MAX)),
        };
        assert!(matches!(
            renewed_lease(state, 30_000),
            Err(StoreError::Invalid(_))
        ));
        let state = state::State {
            now: 0,
            current: None,
        };
        assert!(matches!(
            renewed_lease(state, 30_000),
            Err(StoreError::FleetLeaseLost)
        ));
    }

    proptest! {
        #[test]
        fn renewal_preserves_fence_and_never_shortens_a_live_lease(now in 0i64..=1_000_000, remaining in 1i64..=4_000_000, duration in 30_000i64..=3_600_000) {
            let state = state::State { now, current: Some(lease(now.saturating_add(remaining))) };
            let renewed = renewed_lease(state, duration)?;
            prop_assert_eq!(renewed, lease(now.saturating_add(remaining.max(duration))));
        }
    }
}
