#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
macro_rules! verifiable {
    ($($item:item)*) => { verus! { $($item)* } };
}

#[cfg(not(inventory_verus))]
macro_rules! verifiable {
    ($($item:item)*) => { $($item)* };
}

#[cfg(inventory_verus)]
verus! {

pub open spec fn duplicate_replica_is_waste_spec(
    complete: bool,
    identity_matches: Option<bool>,
    recovery_domain_matches: Option<bool>,
    owner_confirmed: Option<bool>,
    required_distinct_dr: Option<bool>,
    duplicate_gb_month: Option<u64>,
) -> Option<bool> {
    if !complete || identity_matches.is_none() || recovery_domain_matches.is_none()
        || owner_confirmed.is_none() || required_distinct_dr.is_none() || duplicate_gb_month.is_none()
    { None }
    else if identity_matches == Some(false) || recovery_domain_matches == Some(false)
        || owner_confirmed == Some(false) || required_distinct_dr == Some(true)
        || duplicate_gb_month == Some(0)
    { Some(false) }
    else { Some(true) }
}

pub open spec fn expired_at_least_31_days_spec(expires_at_ms: u64, observed_at_ms: u64) -> bool {
    observed_at_ms as int >= expires_at_ms as int + 2_678_400_000
}
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (complete && identity_present && domain_present && owner_present && required_dr_present && quantity_present)
))]
#[cfg_attr(flux, flux::sig(fn(complete: bool, identity_present: bool, domain_present: bool, owner_present: bool, required_dr_present: bool, quantity_present: bool) -> bool[complete && identity_present && domain_present && owner_present && required_dr_present && quantity_present]))]
pub fn duplicate_replica_evidence_complete(
    complete: bool,
    identity_present: bool,
    domain_present: bool,
    owner_present: bool,
    required_dr_present: bool,
    quantity_present: bool,
) -> bool {
    complete
        && identity_present
        && domain_present
        && owner_present
        && required_dr_present
        && quantity_present
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (same_object_version && same_recovery_domain && owner_confirmed && !required_distinct_dr && duplicate_gb_month != 0)
))]
#[cfg_attr(flux, flux::sig(fn(same_object_version: bool, same_recovery_domain: bool, owner_confirmed: bool, required_distinct_dr: bool, duplicate_gb_month: u64) -> bool[same_object_version && same_recovery_domain && owner_confirmed && !required_distinct_dr && duplicate_gb_month != 0]))]
pub fn duplicate_replica_is_waste_value(
    same_object_version: bool,
    same_recovery_domain: bool,
    owner_confirmed: bool,
    required_distinct_dr: bool,
    duplicate_gb_month: u64,
) -> bool {
    same_object_version
        && same_recovery_domain
        && owner_confirmed
        && !required_distinct_dr
        && duplicate_gb_month != 0
}

verifiable! {
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(duplicate_replica_is_waste_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == duplicate_replica_is_waste_spec(complete, identity_matches, recovery_domain_matches, owner_confirmed, required_distinct_dr, duplicate_gb_month)
))]
pub fn duplicate_replica_is_waste(
    complete: bool,
    identity_matches: Option<bool>,
    recovery_domain_matches: Option<bool>,
    owner_confirmed: Option<bool>,
    required_distinct_dr: Option<bool>,
    duplicate_gb_month: Option<u64>,
) -> Option<bool> {
    if !duplicate_replica_evidence_complete(
        complete,
        identity_matches.is_some(),
        recovery_domain_matches.is_some(),
        owner_confirmed.is_some(),
        required_distinct_dr.is_some(),
        duplicate_gb_month.is_some(),
    ) {
        return None;
    }
    match (
        identity_matches,
        recovery_domain_matches,
        owner_confirmed,
        required_distinct_dr,
        duplicate_gb_month,
    ) {
        (Some(identity), Some(domain), Some(owner), Some(required_dr), Some(quantity)) => {
            Some(duplicate_replica_is_waste_value(identity, domain, owner, required_dr, quantity))
        }
        _ => None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == expired_at_least_31_days_spec(expires_at_ms, observed_at_ms)
))]
#[cfg_attr(flux, flux::sig(fn(expires_at_ms: u64, observed_at_ms: u64) -> bool{result: result == (observed_at_ms >= expires_at_ms && observed_at_ms - expires_at_ms >= 2_678_400_000)}))]
pub fn expired_at_least_31_days(expires_at_ms: u64, observed_at_ms: u64) -> bool {
    #[cfg(any(flux, inventory_verus))]
    {
        observed_at_ms >= expires_at_ms && observed_at_ms - expires_at_ms >= 2_678_400_000
    }
    #[cfg(not(any(flux, inventory_verus)))]
    {
        observed_at_ms
            .checked_sub(expires_at_ms)
            .is_some_and(|elapsed_ms| elapsed_ms >= 2_678_400_000)
    }
}
}
