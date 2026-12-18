#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(eligible: bool, deployed: bool, identity_matches: bool, source_matches: bool, scope_complete: bool, field_complete: bool, fresh: bool, empty: bool))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AbsenceGate {
    #[cfg_attr(flux, flux::field(bool[eligible]))]
    pub(crate) eligible: bool,
    #[cfg_attr(flux, flux::field(bool[deployed]))]
    pub(crate) deployed: bool,
    #[cfg_attr(flux, flux::field(bool[identity_matches]))]
    pub(crate) identity_matches: bool,
    #[cfg_attr(flux, flux::field(bool[source_matches]))]
    pub(crate) source_matches: bool,
    #[cfg_attr(flux, flux::field(bool[scope_complete]))]
    pub(crate) scope_complete: bool,
    #[cfg_attr(flux, flux::field(bool[field_complete]))]
    pub(crate) field_complete: bool,
    #[cfg_attr(flux, flux::field(bool[fresh]))]
    pub(crate) fresh: bool,
    #[cfg_attr(flux, flux::field(bool[empty]))]
    pub(crate) empty: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(permitted => ensures
    permitted == (gate.eligible && gate.deployed && gate.identity_matches && gate.source_matches && gate.scope_complete && gate.field_complete && gate.fresh && gate.empty),
))]
#[cfg_attr(flux, flux::sig(fn(gate: AbsenceGate[@eligible, @deployed, @identity_matches, @source_matches, @scope_complete, @field_complete, @fresh, @empty]) -> bool[eligible && deployed && identity_matches && source_matches && scope_complete && field_complete && fresh && empty]))]
pub(crate) fn absence_is_permitted(gate: AbsenceGate) -> bool {
    gate.eligible
        && gate.deployed
        && gate.identity_matches
        && gate.source_matches
        && gate.scope_complete
        && gate.field_complete
        && gate.fresh
        && gate.empty
}
