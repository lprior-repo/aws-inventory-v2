#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(present: bool))]
pub struct PresenceDecision {
    pub present: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(present: bool) -> PresenceDecision{result: result.present == present}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result.present == present))]
pub fn decide_presence(present: bool) -> PresenceDecision {
    PresenceDecision { present }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(source_matches: bool, source_present: bool) -> bool[source_matches && source_present]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (source_matches && source_present)))]
pub fn should_project_source(source_matches: bool, source_present: bool) -> bool {
    source_matches && source_present
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(source_matches: bool) -> bool[!source_matches]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == !source_matches))]
pub fn source_is_additive(source_matches: bool) -> bool {
    !source_matches
}

#[cfg(kani)]
mod kani {
    use super::{decide_presence, should_project_source, source_is_additive};

    #[kani::proof]
    fn every_presence_bit_is_preserved() {
        let present: bool = kani::any();
        let decision = decide_presence(present);
        assert_eq!(decision.present, present);
        assert_eq!(decision.present, present);
    }

    #[kani::proof]
    fn absent_is_not_present_numeric_zero() {
        let state = decide_presence(false);
        let numeric_value_present = false;
        assert!(!state.present);
        assert!(!state.present && !numeric_value_present);
        assert!(should_project_source(true, state.present) == numeric_value_present);
        assert!(source_is_additive(false));
    }
}
