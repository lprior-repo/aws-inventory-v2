#[cfg(inventory_verus)]
use vstd::prelude::{verus_spec, verus_verify};

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (local_region_matches && tier_matches),
))]
pub(super) fn local_tier_admitted(local_region_matches: bool, tier_matches: bool) -> bool {
    local_region_matches && tier_matches
}
