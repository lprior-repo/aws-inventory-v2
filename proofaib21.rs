#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
#[path = "crates/assessment/src/finance/annualized_cost/decision.rs"]
mod annualized_decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    fn main() {
        let eleven = annualized_decision::window_months(2026, 1, 2026, 11, false);
        let twelve = annualized_decision::window_months(2026, 1, 2026, 12, false);
        let one_month = annualized_decision::window_months(2026, 1, 2026, 1, false);
        let zero_duration = annualized_decision::window_months(2026, 1, 2026, 1, true);
        let reversed = annualized_decision::window_months(2026, 2, 2026, 1, false);
        let overlong = annualized_decision::window_months(2026, 1, 2027, 1, false);
        assert(eleven == Some(11u8));
        assert(twelve == Some(12u8));
        assert(one_month == Some(1u8));
        assert(zero_duration == None);
        assert(reversed == None);
        assert(overlong == None);

        let exact_count = annualized_decision::period_count_matches(12, 12);
        let short_count = annualized_decision::period_count_matches(11, 12);
        let one_count = annualized_decision::period_count_matches(1, 1);
        let accepted_value = annualized_decision::publication_candidate(12, 12, Some(120));
        let partial_value = annualized_decision::publication_candidate(11, 12, Some(120));
        let invalid_months = annualized_decision::period_count_matches(12, 0);
        assert(exact_count);
        assert(one_count);
        assert(!short_count);
        assert(!invalid_months);
        assert(accepted_value == Some(120));
        assert(partial_value == None);
        let accepted = annualized_decision::accept_month(true, true, true);
        let incomplete = annualized_decision::accept_month(false, true, true);
        let missing = annualized_decision::accept_month(true, false, true);
        let wrong_period = annualized_decision::accept_month(true, true, false);
        assert(accepted);
        assert(!incomplete);
        assert(!missing);
        assert(!wrong_period);

        let tie_even = annualized_decision::round_rational(2, 1, 2, false);
        let tie_odd = annualized_decision::round_rational(3, 1, 2, false);
        let negative_even = annualized_decision::round_rational(2, 1, 2, true);
        let negative_odd = annualized_decision::round_rational(3, 1, 2, true);
        let fraction = annualized_decision::round_rational(2, 2, 3, false);
        let negative_fraction = annualized_decision::round_rational(2, 2, 3, true);
        let zero_denominator = annualized_decision::round_rational(1, 1, 0, false);
        let excessive_remainder = annualized_decision::round_rational(1, 2, 2, false);
        let positive_overflow = annualized_decision::round_rational(u128::MAX, 0, 1, false);
        let negative_overflow = annualized_decision::round_rational(u128::MAX, 0, 1, true);
        let minimum = annualized_decision::round_rational(
            170_141_183_460_469_231_731_687_303_715_884_105_728_u128,
            0,
            1,
            true,
        );
        assert(tie_even == Some(2i128));
        assert(tie_odd == Some(4i128));
        assert(negative_even == Some(-2i128));
        assert(negative_odd == Some(-4i128));
        assert(fraction == Some(3i128));
        assert(negative_fraction == Some(-3i128));
        assert(zero_denominator == None);
        assert(excessive_remainder == None);
        assert(positive_overflow == None);
        assert(negative_overflow == None);
        assert(minimum == Some(i128::MIN)) by {
            assert(annualized_decision::round_rational_spec(
                170_141_183_460_469_231_731_687_303_715_884_105_728_u128,
                0,
                1,
                true,
            ) == Some(i128::MIN)) by (compute);
        }
    }
}

#[cfg(not(inventory_verus))]
fn main() {}
