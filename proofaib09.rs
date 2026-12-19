#![forbid(unsafe_code)]

#[path = "crates/assessment/src/finance/cost_reconciliation/decision.rs"]
mod decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    proof fn scope_gate_is_incomparable(currency_matches: bool, scopes_match: bool)
        requires currency_matches, !scopes_match,
        ensures decision::decide_comparison_gate(currency_matches, scopes_match, true, true)
            == decision::ComparisonGate::ScopeMismatch,
    {
        assert(currency_matches && !scopes_match);
    }

    proof fn matching_gate_is_comparable()
        ensures decision::decide_comparison_gate(true, true, true, true)
            == decision::ComparisonGate::Comparable,
    {
        assert(true && true && true && true);
    }

    proof fn precision_gate_rejects(precision_matches: bool)
        requires !precision_matches,
        ensures decision::decide_comparison_gate(true, true, true, precision_matches)
            == decision::ComparisonGate::PrecisionMismatch,
    {
        assert(true && true && true && !precision_matches);
    }


    proof fn negative_tolerance_is_rejected(cur: i128, ce: i128, tolerance: i128)
        requires tolerance < 0,
        ensures decision::decide_delta(cur, ce, tolerance).is_err(),
    {
        decision::negative_tolerance_is_rejected(cur, ce, tolerance);
    }

    proof fn out_of_range_subtraction_is_rejected(cur: i128, ce: i128, tolerance: i128)
        requires tolerance >= 0,
            (cur as int - ce as int) < (i128::MIN as int)
                || (cur as int - ce as int) > (i128::MAX as int),
        ensures decision::decide_delta(cur, ce, tolerance).is_err(),
    {
        decision::out_of_range_subtraction_is_rejected(cur, ce, tolerance);
    }

    proof fn successful_delta_is_exact(cur: i128, ce: i128, tolerance: i128)
        requires tolerance >= 0,
            (i128::MIN as int) <= (cur as int - ce as int)
                && (cur as int - ce as int) <= (i128::MAX as int),
        ensures decision::successful_delta_is_exact_spec(
            cur, ce, tolerance, decision::decide_delta(cur, ce, tolerance),
        ),
    {
        decision::successful_delta_is_exact(cur, ce, tolerance);
    }
}

#[cfg(test)]
mod tests {
    use super::decision::{DeltaError, decide_delta};

    #[test]
    fn actual_decision_module_preserves_exact_signed_delta() {
        let result = decide_delta(1_000, 980, 20);
        assert!(matches!(result, Ok(value)
            if value.delta() == 20 && value.within_tolerance()));

        let result = decide_delta(980, 1_000, 20);
        assert!(matches!(result, Ok(value)
            if value.delta() == -20 && value.within_tolerance()));

        assert_eq!(decide_delta(1, 0, -1), Err(DeltaError::NegativeTolerance));
        assert_eq!(decide_delta(i128::MAX, i128::MIN, 0), Err(DeltaError::Overflow));
    }
}
