#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/finance/cost_reconciliation/decision.rs"]
mod cost_reconciliation_decision;

use cost_reconciliation_decision::{
    decide_delta, delta_view, equal_totals_zero_delta, out_of_range_subtraction_is_rejected,
    within_tolerance_view, DeltaDecision, DeltaError,
};
use vstd::prelude::*;

verus! {

/// Equal symbolic totals of every i128 magnitude produce an exact zero delta
/// within any non-negative tolerance on the shared executable decision core.
fn equal_totals_yield_zero_delta(cur: i128, tolerance: i128) -> (result: Result<
    DeltaDecision,
    DeltaError,
>)
    requires
        tolerance >= 0,
    ensures
        match result {
            Ok(decision) => delta_view(decision) == 0int && within_tolerance_view(decision),
            Err(_) => false,
        },
{
    let decided = decide_delta(cur, cur, tolerance);
    proof {
        equal_totals_zero_delta(cur, tolerance);
    }
    decided
}

/// Accepted equal totals preserve the consumer-visible exact zero delta.
fn accepted_case_delta_is_zero_and_within(tolerance: i128) -> (within: bool)
    requires
        tolerance >= 0,
    ensures
        within,
{
    let decided = equal_totals_yield_zero_delta(0, tolerance);
    match decided {
        Ok(decision) => decision.delta() == 0 && decision.within_tolerance(),
        Err(_) => false,
    }
}

/// The zero-delta contract holds for every symbolic equal total, not only a
/// literal zero-valued input.
fn symbolic_equal_totals_stay_within_tolerance(cur: i128, tolerance: i128) -> (within: bool)
    requires
        tolerance >= 0,
    ensures
        within,
{
    let decided = equal_totals_yield_zero_delta(cur, tolerance);
    match decided {
        Ok(decision) => decision.delta() == 0 && decision.within_tolerance(),
        Err(_) => false,
    }
}

/// An out-of-range difference is never reported as a comparable delta.
fn overflow_is_rejected_not_zeroed(cur: i128, ce: i128, tolerance: i128) -> (rejected: bool)
    requires
        tolerance >= 0,
        (cur as int - ce as int) < (i128::MIN as int) || (cur as int - ce as int) > (
        i128::MAX as int),
    ensures
        rejected,
{
    let decided = decide_delta(cur, ce, tolerance);
    proof {
        out_of_range_subtraction_is_rejected(cur, ce, tolerance);
    }
    decided.is_err()
}

} // verus!
fn main() {}
