#[path = "../../crates/assessment/src/ops/o26/decision.rs"]
mod production_o26_decision;

#[cfg(flux)]
extern crate flux_core;

#[cfg_attr(flux, flux::sig(fn(at_80: bool) -> bool[true]))]
fn ninety_five_precedes_eighty(at_80: bool) -> bool {
    production_o26_decision::pressure_precedes(
        production_o26_decision::classify_ratio(false, true, at_80, true),
        production_o26_decision::classify_ratio(false, true, true, false),
    )
}

#[cfg_attr(flux, flux::sig(fn(undefined: bool{undefined}) -> bool[true]))]
fn invalid_denominator_is_unavailable(undefined: bool) -> bool {
    production_o26_decision::pressure_rank(production_o26_decision::classify_ratio(
        undefined, true, true, true,
    )) == 0
}

#[cfg_attr(flux, flux::sig(fn(denominator_undefined: bool, utilization_known: bool) -> bool[!denominator_undefined && utilization_known]))]
fn ratio_is_unavailable_for_invalid_denominator(
    denominator_undefined: bool,
    utilization_known: bool,
) -> bool {
    production_o26_decision::ratio_is_available(denominator_undefined, utilization_known)
}

#[cfg_attr(flux, flux::sig(fn(ratio_available: bool{!ratio_available}) -> bool[false]))]
fn no_headroom_without_ratio(ratio_available: bool) -> bool {
    production_o26_decision::headroom_is_published(ratio_available)
}

#[cfg_attr(flux, flux::sig(fn(ratio_available: bool{!ratio_available}) -> bool[false]))]
fn no_exhaustion_without_ratio(ratio_available: bool) -> bool {
    production_o26_decision::exhaustion_is_published(ratio_available)
}
