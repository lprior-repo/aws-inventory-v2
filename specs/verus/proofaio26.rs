#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
#![crate_type = "lib"]

#[path = "../../crates/assessment/src/ops/o26/decision.rs"]
mod production_o26_decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    use production_o26_decision::{
        classify_band, classify_ratio, denominator_is_available, exhaustion_is_published,
        headroom_is_published, pressure_precedes, pressure_rank, ratio_is_available, QuotaPressure,
    };

    fn critical_band_precedes_high_band() -> (result: bool)
        ensures result,
    {
        let critical = classify_ratio(false, true, true, true);
        let high = classify_ratio(false, true, true, false);
        pressure_precedes(critical, high)
    }

    fn zero_denominator_is_unavailable(undefined: bool) -> (pressure: QuotaPressure)
        requires undefined,
        ensures pressure == QuotaPressure::Unavailable,
    {
        classify_ratio(undefined, true, true, true)
    }

    fn invalid_denominator_hides_ratio() -> (available: bool)
        ensures !available,
    {
        ratio_is_available(true, true)
    }

    fn unavailable_ratio_hides_headroom() -> (published: bool)
        ensures !published,
    {
        headroom_is_published(false)
    }

    fn unavailable_ratio_hides_exhaustion() -> (published: bool)
        ensures !published,
    {
        exhaustion_is_published(false)
    }

    fn unavailable_pressure_sorts_first() -> (result: bool)
        ensures result,
    {
        let unavailable_rank = pressure_rank(QuotaPressure::Unavailable);
        let unknown_rank = pressure_rank(QuotaPressure::Unknown);
        unavailable_rank < unknown_rank
    }

    fn unknown_pressure_sorts_below_verified() -> (result: bool)
        ensures result,
    {
        let unknown_rank = pressure_rank(QuotaPressure::Unknown);
        let high_rank = pressure_rank(QuotaPressure::High);
        unknown_rank < high_rank
    }

    fn classified_ratio_orders_critical_before_high() -> (result: bool)
        ensures result,
    {
        let critical = classify_ratio(false, true, true, true);
        let high = classify_ratio(false, true, true, false);
        pressure_precedes(critical, high)
    }
}
