#![allow(unexpected_cfgs)]

#[cfg(flux)]
extern crate flux_core;

#[path = "../../../crates/assessment/src/maps/financial/decision.rs"]
mod production;

#[path = "../../../crates/assessment/src/finance/attribution_coverage/decision/state.rs"]
mod coverage_state;

use coverage_state::{AttributionCoverageState, attribution_state_for};
use production::{
    AmountError, AmountInput, CurLineAttribution, FinancialClass, class_for_attribution,
    classify_amount,
};

#[cfg_attr(flux, flux::sig(fn() -> Result<production::FinancialDelta[10, 0], AmountError>[true]))]
fn attributed_valid_amount_is_accepted() -> Result<production::FinancialDelta, AmountError> {
    classify_amount(
        AmountInput::Valid(10),
        class_for_attribution(CurLineAttribution::Matched),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> Result<production::FinancialDelta[0, 10], AmountError>[true]))]
fn unattributed_valid_amount_is_accepted() -> Result<production::FinancialDelta, AmountError> {
    classify_amount(
        AmountInput::Valid(10),
        class_for_attribution(CurLineAttribution::Unresolved),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> Result<production::FinancialDelta, AmountError[0]>[false]))]
fn missing_amount_is_rejected() -> Result<production::FinancialDelta, AmountError> {
    classify_amount(AmountInput::Missing, FinancialClass::Unattributed)
}

#[cfg_attr(flux, flux::sig(fn() -> Result<production::FinancialDelta, AmountError[1]>[false]))]
fn invalid_amount_is_rejected() -> Result<production::FinancialDelta, AmountError> {
    classify_amount(AmountInput::Invalid, FinancialClass::Attributed)
}

#[cfg_attr(flux, flux::sig(fn(observed: usize{observed > 0}) -> AttributionCoverageState[1]))]
fn incomplete_graph_is_partial(observed: usize) -> AttributionCoverageState {
    attribution_state_for(false, observed, 0)
}

#[cfg_attr(flux, flux::sig(fn(observed: usize{observed > 0}) -> AttributionCoverageState[2]))]
fn complete_graph_is_complete(observed: usize) -> AttributionCoverageState {
    attribution_state_for(true, observed, 0)
}

#[cfg_attr(flux, flux::sig(fn(unresolved: usize) -> AttributionCoverageState[0]))]
fn no_observed_lines_are_unknown(unresolved: usize) -> AttributionCoverageState {
    attribution_state_for(false, 0, unresolved)
}
