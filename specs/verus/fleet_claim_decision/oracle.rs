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
fn main() -> Result<(), &'static str> {
    let account = AccountId("fixture");
    let owner = FleetOwner("a");
    let hash = [1; 32];
    for phase in 0..4 {
        for so in 0..2 {
            for sh in 0..2 {
                for active in 0..2 {
                    for em in 0..3 {
                        for tm in 0..3 {
                            let now = match tm {
                                1 => i64::MAX - 1,
                                2 => i64::MAX - 30_000,
                                _ => 5,
                            };
                            let current = (phase != 0).then(|| FleetLease {
                                account: account.clone(),
                                owner: if so == 1 {
                                    owner.clone()
                                } else {
                                    FleetOwner("b")
                                },
                                epoch: match em {
                                    1 => i64::MAX,
                                    2 => i64::MAX - 1,
                                    _ => 7,
                                },
                                contract_hash: if sh == 1 { hash } else { [2; 32] },
                                lease_until_ms: now - 2 + phase,
                            });
                            let state = state::State { now, current };
                            let (tag, epoch, until) = match decide(
                                &account,
                                &owner,
                                &hash,
                                30_000,
                                &state,
                                active == 1,
                            ) {
                                Err(StoreError::FleetContractMismatch) => (1, 0, 0),
                                Ok(None) => (2, 0, 0),
                                Err(StoreError::FleetLeaseEpochExhausted) => (4, 0, 0),
                                Err(StoreError::Invalid("fleet lease deadline overflow")) => {
                                    (5, 0, 0)
                                }
                                Err(StoreError::Invalid(_)) => {
                                    return Err("distinct unclassified Rust error");
                                }
                                Ok(Some(lease)) => {
                                    if lease.account != account
                                        || lease.owner != owner
                                        || lease.contract_hash != hash
                                    {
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
                            if (969_998..=1_000_000).contains(&epoch)
                                || (969_998..=1_000_000).contains(&until)
                            {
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
                            println!("{phase},{so},{sh},{active},{em},{tm},{tag},{epoch},{until}");
                        }
                    }
                }
            }
        }
    }
    Ok(())
}
