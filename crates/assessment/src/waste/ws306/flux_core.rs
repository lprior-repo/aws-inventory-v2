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

verifiable! {
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if !complete || identity_matches.is_none() || recovery_domain_matches.is_none()
        || owner_confirmed.is_none() || required_distinct_dr.is_none() || duplicate_gb_month.is_none()
    { None }
    else if identity_matches == Some(false) || recovery_domain_matches == Some(false)
        || owner_confirmed == Some(false) || required_distinct_dr == Some(true)
        || duplicate_gb_month == Some(0)
    { Some(false) }
    else { Some(true) }
))]
#[cfg_attr(flux, flux::sig(fn(complete: bool, identity_matches: Option<bool>, recovery_domain_matches: Option<bool>, owner_confirmed: Option<bool>, required_distinct_dr: Option<bool>, duplicate_gb_month: Option<u64>) -> Option<bool{v: v == (identity_matches == Some(true) && recovery_domain_matches == Some(true) && owner_confirmed == Some(true) && required_distinct_dr == Some(false) && duplicate_gb_month != Some(0))}>[complete && identity_matches.is_some() && recovery_domain_matches.is_some() && owner_confirmed.is_some() && required_distinct_dr.is_some() && duplicate_gb_month.is_some()]))]
pub fn duplicate_replica_is_waste(
    complete: bool,
    identity_matches: Option<bool>,
    recovery_domain_matches: Option<bool>,
    owner_confirmed: Option<bool>,
    required_distinct_dr: Option<bool>,
    duplicate_gb_month: Option<u64>,
) -> Option<bool> {
    if !complete
        || identity_matches.is_none()
        || recovery_domain_matches.is_none()
        || owner_confirmed.is_none()
        || required_distinct_dr.is_none()
        || duplicate_gb_month.is_none()
    {
        return None;
    }
    if identity_matches == Some(false)
        || recovery_domain_matches == Some(false)
        || owner_confirmed == Some(false)
        || required_distinct_dr == Some(true)
        || duplicate_gb_month == Some(0)
    {
        return Some(false);
    }
    Some(true)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (observed_at_ms >= expires_at_ms && observed_at_ms - expires_at_ms >= 2_678_400_000)
))]
#[cfg_attr(flux, flux::sig(fn(expires_at_ms: u64, observed_at_ms: u64) -> bool{result: result == (observed_at_ms >= expires_at_ms && observed_at_ms - expires_at_ms >= 2_678_400_000)}))]
pub fn expired_at_least_31_days(expires_at_ms: u64, observed_at_ms: u64) -> bool {
    observed_at_ms.saturating_sub(expires_at_ms) >= 31 * 24 * 60 * 60 * 1000
}
}
