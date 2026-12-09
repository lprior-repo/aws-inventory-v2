use vstd::prelude::*;
verus! {
spec fn agrees(active: bool, present: bool, same_owner: bool, same_hash: bool,
  now: i64, old_epoch: i64, old_until: i64, lease_ms: i64,
  result: (u8, i64, i64)) -> bool {
    let live = present && old_until > now;
    let contract_ok = present && same_hash;
    let prior = if present { old_epoch as int } else { 0 };
    let new_until = now + lease_ms;
    let invalid_contract = (active && !contract_ok)
        || (live && same_owner && !same_hash);
    &&& (result.0 == 1 <==> invalid_contract)
    &&& (result.0 == 2 <==> !invalid_contract && live && !same_owner)
    &&& (result.0 == 3 <==> !invalid_contract && live && same_owner)
    &&& (result.0 == 4 <==> !invalid_contract && !live && prior == i64::MAX as int)
    &&& (result.0 == 5 <==> !invalid_contract && !live
         && prior < i64::MAX as int && new_until > i64::MAX as int)
    &&& (result.0 == 6 <==> !invalid_contract && !live
         && prior < i64::MAX as int && new_until <= i64::MAX as int)
    &&& (1 <= result.0 && result.0 <= 6)
    &&& ((result.0 == 3) ==> result.1 == old_epoch && result.2 == old_until)
    &&& ((result.0 == 6) ==> result.1 == prior + 1 && result.2 == new_until)
    &&& ((result.0 != 3 && result.0 != 6) ==> result.1 == 0 && result.2 == 0)
}
fn classify(active: bool, present: bool, same_owner: bool, same_hash: bool,
   now: i64, old_epoch: i64, old_until: i64, lease_ms: i64)
   -> (result: (u8, i64, i64))
   requires now >= 0, lease_ms > 0, old_epoch >= 0
   ensures agrees(active, present, same_owner, same_hash, now,
                  old_epoch, old_until, lease_ms, result)
{
    if active && !(present && same_hash) {
        return (1, 0, 0);
    }
    if present && old_until > now {
        if !same_owner {
            return (2, 0, 0);
        }
        if !same_hash {
            return (1, 0, 0);
        }
        return (3, old_epoch, old_until);
    }
    let prior = if present { old_epoch } else { 0 };
    match prior.checked_add(1) {
        None => (4, 0, 0),
        Some(epoch) => match now.checked_add(lease_ms) {
            None => (5, 0, 0),
            Some(until) => (6, epoch, until),
        }
    }
}
}
#[allow(dead_code)]
fn main() -> Result<(), &'static str> {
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
                            let old_epoch = match em {
                                1 => i64::MAX,
                                2 => i64::MAX - 1,
                                _ => 7,
                            };
                            let (tag, epoch, until) = classify(
                                active == 1,
                                phase != 0,
                                so == 1,
                                sh == 1,
                                now,
                                old_epoch,
                                now - 2 + phase,
                                30_000,
                            );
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
