use super::lease_expiry::lease_is_live;
use super::{FleetLease, FleetOwner};
use crate::inventory::StoreError;
use inventory_core::inventory::AccountId;
use sqlx::{Postgres, Row, Transaction};

// The clock CTE consumes the locked row before reading wall-clock time. A lock
// wait must not allow an already-expired owner to pass a stale timestamp check.
macro_rules! read {
    ($strength:literal) => {
        concat!(
            "WITH locked AS MATERIALIZED (SELECT owner::text,epoch,contract_hash,lease_until FROM inventory.fleet_accounts WHERE account=$1 FOR ",
            $strength,
            "), ",
            "clock AS MATERIALIZED (SELECT floor(extract(epoch FROM clock_timestamp())*1000)::bigint AS now FROM (SELECT count(*) FROM locked) held) ",
            "SELECT clock.now,locked.owner,locked.epoch,locked.contract_hash,locked.lease_until FROM clock LEFT JOIN locked ON true"
        )
    };
}
const READ: &str = read!("UPDATE");
const READ_SHARED: &str = read!("SHARE");

pub(super) struct State {
    pub now: i64,
    pub current: Option<FleetLease>,
}

pub(super) async fn lock(
    tx: &mut Transaction<'_, Postgres>,
    account: &AccountId,
) -> Result<State, StoreError> {
    read(tx, account, READ).await
}

async fn read(
    tx: &mut Transaction<'_, Postgres>,
    account: &AccountId,
    statement: &'static str,
) -> Result<State, StoreError> {
    let row = sqlx::query(statement)
        .bind(account.as_str())
        .fetch_one(&mut **tx)
        .await?;
    let now: i64 = row.try_get("now")?;
    if now < 0 {
        return Err(StoreError::Invalid(
            "database clock is before the Unix epoch",
        ));
    }
    let owner: Option<&str> = row.try_get("owner")?;
    let current = match owner {
        None => None,
        Some(owner) => {
            let hash: &[u8] = row.try_get("contract_hash")?;
            Some(FleetLease {
                account: account.clone(),
                owner: FleetOwner::parse(owner)?,
                epoch: row.try_get("epoch")?,
                contract_hash: hash
                    .try_into()
                    .map_err(|_| StoreError::Invalid("invalid fleet contract hash"))?,
                lease_until_ms: row.try_get("lease_until")?,
            })
        }
    };
    Ok(State { now, current })
}

pub(super) fn matches(current: &FleetLease, expected: &FleetLease) -> bool {
    current.account == expected.account
        && current.owner == expected.owner
        && current.epoch == expected.epoch
        && current.contract_hash == expected.contract_hash
}

pub(super) async fn require(
    tx: &mut Transaction<'_, Postgres>,
    expected: &FleetLease,
) -> Result<State, StoreError> {
    live(lock(tx, expected.account()).await?, expected)
}

pub(super) async fn require_shared(
    tx: &mut Transaction<'_, Postgres>,
    expected: &FleetLease,
) -> Result<State, StoreError> {
    live(read(tx, expected.account(), READ_SHARED).await?, expected)
}

fn live(state: State, expected: &FleetLease) -> Result<State, StoreError> {
    if !state.current.as_ref().is_some_and(|current| {
        matches(current, expected) && lease_is_live(current.lease_until_ms, state.now)
    }) {
        return Err(StoreError::FleetLeaseLost);
    }
    Ok(state)
}

pub(super) async fn write(
    tx: &mut Transaction<'_, Postgres>,
    lease: &FleetLease,
) -> Result<(), StoreError> {
    sqlx::query(
        "INSERT INTO inventory.fleet_accounts(account,owner,epoch,contract_hash,lease_until) \
         VALUES($1,$2::uuid,$3,$4,$5) ON CONFLICT(account) DO UPDATE \
         SET owner=EXCLUDED.owner,epoch=EXCLUDED.epoch,contract_hash=EXCLUDED.contract_hash,lease_until=EXCLUDED.lease_until",
    )
    .bind(lease.account.as_str())
    .bind(lease.owner.as_str())
    .bind(lease.epoch)
    .bind(lease.contract_hash.as_slice())
    .bind(lease.lease_until_ms)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
