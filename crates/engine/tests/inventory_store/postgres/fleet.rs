#[path = "fleet/clock.rs"]
mod clock;
#[path = "fleet/contracts.rs"]
mod contracts;
#[path = "fleet/guards.rs"]
mod guards;
#[path = "fleet/leases.rs"]
mod leases;

use super::{PgPool, PgStore, TestResult, run, support, work};
use inventory_core::inventory::AccountId;
use inventory_engine::inventory::{FleetLease, FleetOwner, InventoryStore, StoreError, SweepId};

const ACCOUNT: &str = "123456789012";
const OTHER_ACCOUNT: &str = "111111111111";
const CONTRACT: [u8; 32] = [1; 32];

fn owner(id: u8) -> TestResult<FleetOwner> {
    Ok(FleetOwner::parse(&format!(
        "00000000-0000-4000-8000-{id:012x}"
    ))?)
}

async fn acquire(store: &PgStore, id: u8) -> TestResult<FleetLease> {
    Ok(store
        .claim_fleet(&AccountId::parse(ACCOUNT)?, &owner(id)?, &CONTRACT, 30_000)
        .await?
        .ok_or("coordinator unexpectedly busy")?)
}

async fn expire(pool: &PgPool) -> TestResult {
    sqlx::query("UPDATE inventory.fleet_accounts SET lease_until=1 WHERE account=$1")
        .bind(ACCOUNT)
        .execute(pool)
        .await?;
    Ok(())
}

async fn admit(store: &PgStore, lease: &FleetLease, id: &str) -> TestResult<SweepId> {
    let scoped = store.fleet_store(lease);
    let sweep = SweepId::new(id.to_owned())?;
    scoped
        .create_sweep_manifest(&sweep, lease.account())
        .await?;
    scoped.seed_works(&[work(id, None)?]).await?;
    Ok(sweep)
}

#[test]
fn owner_requires_non_nil_uuid_and_normalizes_hex_case() -> TestResult {
    for bad in [
        "",
        "owner",
        "00000000-0000-0000-0000-000000000000",
        "00000000-0000-4000-8000-00000000000z",
        "000000000000-4000-8000-000000000001",
    ] {
        assert!(FleetOwner::parse(bad).is_err(), "{bad}");
    }
    let parsed = FleetOwner::parse("ABCDEF00-0000-4000-8000-000000000001")?;
    assert_eq!(parsed.as_str(), "abcdef00-0000-4000-8000-000000000001");
    Ok(())
}
