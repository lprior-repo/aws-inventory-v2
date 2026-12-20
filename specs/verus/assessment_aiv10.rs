#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/maps/financial/decision.rs"]
mod production_decision;

use production_decision::{
    class_for_attribution, AmountError, AmountInput, CurLineAttribution, FinancialAvailability,
    FinancialDelta,
};

use vstd::prelude::*;

verus! {

/// A CUR line with a resource ID takes the same Attributed class selected by
/// production FinancialView::from_report for Attribution::Matched.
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

/// A CUR line without a resource ID remains separate instead of becoming zero
/// or being added to the attributed resource total.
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
        result.is_err(),
        result->Err_0 == AmountError::Missing,
{
    production_decision::classify_amount(
        AmountInput::Missing,
        class_for_attribution(CurLineAttribution::Unresolved),
    )
}

fn invalid_amount_is_a_typed_error_not_zero() -> (result: Result<FinancialDelta, AmountError>)
    ensures
        result.is_err(),
        result->Err_0 == AmountError::Invalid,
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

fn main() {
}

} // verus!
