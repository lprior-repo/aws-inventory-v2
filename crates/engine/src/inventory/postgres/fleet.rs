mod coordinate;
mod lease_expiry;
mod state;
mod types;
mod wrapper;

pub use coordinate::PgFleetRenewal;
pub use types::{FleetLease, FleetOwner};
pub use wrapper::PgFleetStore;

use super::PgStore;
use crate::inventory::StoreError;
use inventory_core::inventory::AccountId;
use sqlx::{Postgres, Transaction};

pub(super) const CREATE: &str = concat!(
    "CREATE TABLE IF NOT EXISTS inventory.fleet_accounts(",
    "account text PRIMARY KEY CHECK(account ~ '^[0-9]{12}$'),",
    "owner uuid NOT NULL CHECK(owner<>'00000000-0000-0000-0000-000000000000'::uuid),",
    "epoch bigint NOT NULL CHECK(epoch>0),",
    "contract_hash bytea NOT NULL CHECK(octet_length(contract_hash)=32),",
    "lease_until bigint NOT NULL CHECK(lease_until>=0))"
);

impl PgStore {
    pub fn fleet_store(&self, lease: &FleetLease) -> PgFleetStore<'_> {
        PgFleetStore {
            store: self,
            lease: lease.clone(),
        }
    }
}

pub(super) async fn validate(
    tx: &mut Transaction<'_, Postgres>,
    guard: Option<&FleetLease>,
    account: &AccountId,
) -> Result<(), StoreError> {
    if let Some(present_guard) = guard {
        same_account(present_guard, account)?;
        state::require(tx, present_guard).await?;
    }
    Ok(())
}

pub(super) async fn validate_shared(
    tx: &mut Transaction<'_, Postgres>,
    guard: &FleetLease,
) -> Result<(), StoreError> {
    state::require_shared(tx, guard).await?;
    Ok(())
}

fn same_account(guard: &FleetLease, account: &AccountId) -> Result<(), StoreError> {
    if guard.account() != account {
        return Err(StoreError::AccountMismatch(
            account.clone(),
            Some(guard.account().clone()),
        ));
    }
    Ok(())
}
