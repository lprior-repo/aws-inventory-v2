#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/maps/financial/decision.rs"]
mod production_decision;

#[path = "../../crates/assessment/src/finance/attribution_coverage/decision/state.rs"]
mod production_coverage_state;

use production_coverage_state::{AttributionCoverageState, attribution_state_for};
use production_decision::{
    AmountError, AmountInput, CurLineAttribution, FinancialAvailability, FinancialDelta,
    class_for_attribution,
};

use vstd::prelude::*;

verus! {

fn cur_line_with_resource_id_maps_to_attributed(amount: i128) -> (result: Result<
    FinancialDelta,
    AmountError,
>)
    ensures
        result == Ok(FinancialDelta { attributed: amount, unattributed: 0 }),
{
    production_decision::classify_amount(
        AmountInput::Valid(amount),
        class_for_attribution(CurLineAttribution::Matched),
    )
}

fn cur_line_without_resource_id_remains_unattributed(amount: i128) -> (result: Result<
    FinancialDelta,
    AmountError,
>)
    ensures
        result == Ok(FinancialDelta { attributed: 0, unattributed: amount }),
{
    production_decision::classify_amount(
        AmountInput::Valid(amount),
        class_for_attribution(CurLineAttribution::Unresolved),
    )
}

fn missing_amount_is_a_typed_error_not_zero() -> (result: Result<FinancialDelta, AmountError>)
    ensures
        result is Err && result->Err_0 == AmountError::Missing,
{
    production_decision::classify_amount(
        AmountInput::Missing,
        class_for_attribution(CurLineAttribution::Unresolved),
    )
}

fn invalid_amount_is_a_typed_error_not_zero() -> (result: Result<FinancialDelta, AmountError>)
    ensures
        result is Err && result->Err_0 == AmountError::Invalid,
{
    production_decision::classify_amount(
        AmountInput::Invalid,
        class_for_attribution(CurLineAttribution::Unresolved),
    )
}

fn no_cur_lines_are_unavailable() -> (availability: FinancialAvailability)
    ensures
        availability == FinancialAvailability::Unavailable,
{
    production_decision::availability(0)
}

fn present_cur_lines_are_available(line_count: usize) -> (availability: FinancialAvailability)
    requires
        line_count > 0,
    ensures
        availability == FinancialAvailability::Available,
{
    production_decision::availability(line_count)
}

fn incomplete_graph_with_matched_lines_is_partial(
    observed: usize,
) -> (state: AttributionCoverageState)
    requires
        observed > 0,
    ensures
        state == AttributionCoverageState::Partial,
{
    attribution_state_for(false, observed, 0)
}

fn complete_graph_without_unresolved_lines_is_complete(
    observed: usize,
) -> (state: AttributionCoverageState)
    requires
        observed > 0,
    ensures
        state == AttributionCoverageState::Complete,
{
    attribution_state_for(true, observed, 0)
}

fn no_observed_lines_are_unknown(unresolved: usize) -> (state: AttributionCoverageState)
    ensures
        state == AttributionCoverageState::Unknown,
{
    attribution_state_for(false, 0, unresolved)
}

fn main() {
}

} // verus!
