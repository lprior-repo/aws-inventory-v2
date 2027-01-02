use std::io::Write as _;

#[derive(Clone, Debug, PartialEq)]
struct AccountId(&'static str);
#[derive(Clone, Debug, PartialEq)]
struct FleetOwner(&'static str);
#[derive(Clone, Debug)]
struct FleetLease {
    account: AccountId,
    owner: FleetOwner,
    epoch: i64,
    contract_hash: [u8; 32],
    lease_until_ms: i64,
}
#[derive(Debug)]
enum StoreError {
    FleetContractMismatch,
    FleetLeaseEpochExhausted,
    Invalid(&'static str),
}
mod state {
    pub(super) struct State {
        pub(super) now: i64,
        pub(super) current: Option<super::FleetLease>,
    }
}
include!("exact.rs");

#[derive(Clone, Copy)]
struct OracleCase {
    phase: i64,
    so: i64,
    sh: i64,
    active: i64,
    em: i64,
    tm: i64,
}

fn emit(args: std::fmt::Arguments<'_>) {
    if let Err(error) = writeln!(std::io::stdout().lock(), "{args}") {
        panic!("failed printing to stdout: {error}");
    }
}

fn oracle_case(
    case: OracleCase,
    account: &AccountId,
    owner: &FleetOwner,
    hash: &[u8; 32],
) -> Result<(), &'static str> {
    let now = match case.tm {
        1 => i64::MAX - 1,
        2 => i64::MAX - 30_000,
        _ => 5,
    };
    let current = (case.phase != 0).then(|| FleetLease {
        account: account.clone(),
        owner: if case.so == 1 {
            owner.clone()
        } else {
            FleetOwner("b")
        },
        epoch: match case.em {
            1 => i64::MAX,
            2 => i64::MAX - 1,
            _ => 7,
        },
        contract_hash: if case.sh == 1 { *hash } else { [2; 32] },
        lease_until_ms: now - 2 + case.phase,
    });
    let state = state::State { now, current };
    let (tag, epoch, until) = match decide(account, owner, hash, 30_000, &state, case.active == 1) {
        Err(StoreError::FleetContractMismatch) => (1, 0, 0),
        Ok(None) => (2, 0, 0),
        Err(StoreError::FleetLeaseEpochExhausted) => (4, 0, 0),
        Err(StoreError::Invalid("fleet lease deadline overflow")) => (5, 0, 0),
        Err(StoreError::Invalid(_)) => {
            return Err("distinct unclassified Rust error");
        }
        Ok(Some(lease)) => {
            if lease.account != *account || lease.owner != *owner || lease.contract_hash != *hash {
                return Err("wrong native lease identity");
            }
            let replayed = state
                .current
                .as_ref()
                .is_some_and(|old| old.epoch == lease.epoch);
            (
                if replayed { 3 } else { 6 },
                lease.epoch,
                lease.lease_until_ms,
            )
        }
    };
    if (969_998..=1_000_000).contains(&epoch) || (969_998..=1_000_000).contains(&until) {
        return Err("ambiguous number projection");
    }
    let epoch = if epoch >= i64::MAX - 30_002 {
        1_000_000 - (i64::MAX - epoch)
    } else {
        epoch
    };
    let until = if until >= i64::MAX - 30_002 {
        1_000_000 - (i64::MAX - until)
    } else {
        until
    };
    emit(format_args!(
        "{},{},{},{},{},{},{tag},{epoch},{until}",
        case.phase, case.so, case.sh, case.active, case.em, case.tm
    ));
    Ok(())
}

fn emit_epoch(
    case: OracleCase,
    account: &AccountId,
    owner: &FleetOwner,
    hash: &[u8; 32],
) -> Result<(), &'static str> {
    for tm in 0..3 {
        oracle_case(OracleCase { tm, ..case }, account, owner, hash)?;
    }
    Ok(())
}

fn emit_active(
    case: OracleCase,
    account: &AccountId,
    owner: &FleetOwner,
    hash: &[u8; 32],
) -> Result<(), &'static str> {
    for em in 0..3 {
        emit_epoch(OracleCase { em, ..case }, account, owner, hash)?;
    }
    Ok(())
}

fn emit_contract(
    case: OracleCase,
    account: &AccountId,
    owner: &FleetOwner,
    hash: &[u8; 32],
) -> Result<(), &'static str> {
    for active in 0..2 {
        emit_active(OracleCase { active, ..case }, account, owner, hash)?;
    }
    Ok(())
}

fn emit_owner(
    case: OracleCase,
    account: &AccountId,
    owner: &FleetOwner,
    hash: &[u8; 32],
) -> Result<(), &'static str> {
    for sh in 0..2 {
        emit_contract(OracleCase { sh, ..case }, account, owner, hash)?;
    }
    Ok(())
}

fn main() -> Result<(), &'static str> {
    let account = AccountId("fixture");
    let owner = FleetOwner("a");
    let hash = [1; 32];
    for phase in 0..4 {
        for so in 0..2 {
            emit_owner(
                OracleCase {
                    phase,
                    so,
                    sh: 0,
                    active: 0,
                    em: 0,
                    tm: 0,
                },
                &account,
                &owner,
                &hash,
            )?;
        }
    }
    Ok(())
}
