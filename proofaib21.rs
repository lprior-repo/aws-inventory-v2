#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
#[path = "crates/assessment/src/finance/annualized_cost/decision.rs"]
mod annualized_decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

proof fn complete_window_yields_annualized_publication_with_basis(
    complete_months: usize,
    expected_months: u8,
    units: i128,
    basis: annualized_decision::WindowBasis,
)
    requires
        annualized_decision::period_count_matches_spec(complete_months, expected_months as usize),
        basis.months == expected_months,
        basis.observed_complete,
        annualized_decision::window_months_spec(
            basis.start_year,
            basis.start_month,
            basis.end_year,
            basis.end_month,
            basis.zero_duration,
        ) == Some(expected_months),
    ensures
        annualized_decision::publication_with_basis_spec(
            complete_months,
            expected_months,
            Some(units),
            basis,
        ) == Some(
            annualized_decision::AnnualizedPublication { annualized_units: units, window: basis },
        ),
{
}

proof fn complete_observed_window_preserves_exact_scale(
    complete_months: usize,
    expected_months: u8,
    units: i128,
    scale: annualized_decision::ScaleBasis,
    basis: annualized_decision::WindowBasis,
)
    requires
        annualized_decision::period_count_matches_spec(complete_months, expected_months as usize),
        basis.months == expected_months,
        basis.observed_complete,
        annualized_decision::window_months_spec(
            basis.start_year,
            basis.start_month,
            basis.end_year,
            basis.end_month,
            basis.zero_duration,
        ) == Some(expected_months),
        annualized_decision::round_rational_spec(
            scale.quotient,
            scale.remainder,
            scale.denominator,
            scale.negative,
        ) == Some(units),
    ensures
        annualized_decision::publication_with_scale_spec(
            complete_months,
            expected_months,
            scale,
            basis,
        ) == Some(
            annualized_decision::AnnualizedPublication { annualized_units: units, window: basis },
        ),
{
}

proof fn incomplete_observed_coverage_has_no_scaled_publication(
    complete_months: usize,
    expected_months: u8,
    scale: annualized_decision::ScaleBasis,
    basis: annualized_decision::WindowBasis,
)
    requires
        !basis.observed_complete,
    ensures
        annualized_decision::publication_with_scale_spec(
            complete_months,
            expected_months,
            scale,
            basis,
        ) == None,
{
}

proof fn incomplete_window_has_no_annualized_publication(
    complete_months: usize,
    expected_months: u8,
    units: Option<i128>,
    basis: annualized_decision::WindowBasis,
)
    requires
        !annualized_decision::period_count_matches_spec(complete_months, expected_months as usize),
    ensures
        annualized_decision::publication_with_basis_spec(
            complete_months,
            expected_months,
            units,
            basis,
        ) == None,
{
}

proof fn invalid_window_basis_has_no_annualized_publication(
    complete_months: usize,
    expected_months: u8,
    units: Option<i128>,
    basis: annualized_decision::WindowBasis,
)
    requires
        basis.months != expected_months || annualized_decision::window_months_spec(
            basis.start_year,
            basis.start_month,
            basis.end_year,
            basis.end_month,
            basis.zero_duration,
        ) != Some(expected_months),
    ensures
        annualized_decision::publication_with_basis_spec(
            complete_months,
            expected_months,
            units,
            basis,
        ) == None,
{
}

fn production_publication_with_basis(
    complete_months: usize,
    expected_months: u8,
    units: Option<i128>,
    basis: annualized_decision::WindowBasis,
) -> (result: Option<annualized_decision::AnnualizedPublication>)
    ensures
        result == annualized_decision::publication_with_basis_spec(
            complete_months,
            expected_months,
            units,
            basis,
        ),
{
    annualized_decision::publication_with_basis(complete_months, expected_months, units, basis)
}

fn production_publication_with_scale(
    complete_months: usize,
    expected_months: u8,
    scale: annualized_decision::ScaleBasis,
    basis: annualized_decision::WindowBasis,
) -> (result: Option<annualized_decision::AnnualizedPublication>)
    ensures
        result == annualized_decision::publication_with_scale_spec(
            complete_months,
            expected_months,
            scale,
            basis,
        ),
{
    annualized_decision::publication_with_scale(complete_months, expected_months, scale, basis)
}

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
    let basis = annualized_decision::WindowBasis {
        start_year: 2026,
        start_month: 1,
        end_year: 2026,
        end_month: 12,
        zero_duration: false,
        months: 12,
        observed_complete: true,
    };
    let accepted_publication = annualized_decision::publication_with_basis(
        12,
        12,
        Some(120),
        basis,
    );
    let partial_publication = annualized_decision::publication_with_basis(11, 12, Some(120), basis);
    let wrong_basis = annualized_decision::WindowBasis {
        start_year: 2026,
        start_month: 1,
        end_year: 2026,
        end_month: 12,
        zero_duration: false,
        months: 11,
        observed_complete: true,
    };
    let mismatched_publication = annualized_decision::publication_with_basis(
        12,
        12,
        Some(120),
        wrong_basis,
    );
    let expected_publication = annualized_decision::AnnualizedPublication {
        annualized_units: 120,
        window: basis,
    };
    assert(accepted_publication == Some(expected_publication));
    assert(partial_publication == None);
    assert(mismatched_publication == None);
    let scale = annualized_decision::ScaleBasis {
        quotient: 120,
        remainder: 0,
        denominator: 1,
        negative: false,
    };
    let scaled_publication = annualized_decision::publication_with_scale(12, 12, scale, basis);
    assert(scaled_publication == Some(expected_publication));
    let unobserved_basis = annualized_decision::WindowBasis {
        start_year: 2026,
        start_month: 1,
        end_year: 2026,
        end_month: 12,
        zero_duration: false,
        months: 12,
        observed_complete: false,
    };
    let stale_publication = annualized_decision::publication_with_scale(
        12,
        12,
        scale,
        unobserved_basis,
    );
    assert(stale_publication == None);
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

} // verus!
#[cfg(not(inventory_verus))]
fn main() {}
