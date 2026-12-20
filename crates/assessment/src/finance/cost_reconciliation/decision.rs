#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(delta: int, within_tolerance: bool))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeltaDecision {
    #[cfg_attr(flux, flux::field(i128[delta]))]
    delta: i128,
    #[cfg_attr(flux, flux::field(bool[within_tolerance]))]
    within_tolerance: bool,
}

#[cfg(inventory_verus)]
verus! {
pub closed spec fn delta_view(decision: DeltaDecision) -> int {
    decision.delta as int
}

pub closed spec fn within_tolerance_view(decision: DeltaDecision) -> bool {
    decision.within_tolerance
}
}

impl DeltaDecision {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result as int == delta_view(self),))]
    pub const fn delta(self) -> i128 {
        self.delta
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == within_tolerance_view(self),))]
    pub const fn within_tolerance(self) -> bool {
        self.within_tolerance
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeltaError {
    NegativeTolerance,
    Overflow,
}

#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComparisonGate {
    #[cfg_attr(flux, flux::variant(ComparisonGate[0]))]
    Comparable,
    #[cfg_attr(flux, flux::variant(ComparisonGate[1]))]
    ScopeMismatch,
    #[cfg_attr(flux, flux::variant(ComparisonGate[2]))]
    CurrencyMismatch,
    #[cfg_attr(flux, flux::variant(ComparisonGate[3]))]
    PrecisionMismatch,
}

#[cfg(inventory_verus)]
verus! {
pub open spec fn decide_comparison_gate_spec(
    currency_matches_scope: bool,
    scope_matches: bool,
    ce_currency_matches: bool,
    precision_matches: bool,
) -> ComparisonGate {
    if !currency_matches_scope {
        ComparisonGate::CurrencyMismatch
    } else if !scope_matches {
        ComparisonGate::ScopeMismatch
    } else if !ce_currency_matches {
        ComparisonGate::CurrencyMismatch
    } else if !precision_matches {
        ComparisonGate::PrecisionMismatch
    } else {
        ComparisonGate::Comparable
    }
}
}

#[cfg_attr(flux, flux::sig(fn(currency_matches_scope: bool, scope_matches: bool, ce_currency_matches: bool, precision_matches: bool) -> ComparisonGate[
    if !currency_matches_scope { 2 }
    else if !scope_matches { 1 }
    else if !ce_currency_matches { 2 }
    else if !precision_matches { 3 }
    else { 0 }
]))]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(decide_comparison_gate_spec)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == decide_comparison_gate_spec(
        currency_matches_scope, scope_matches, ce_currency_matches, precision_matches,
    ),
))]
pub fn decide_comparison_gate(
    currency_matches_scope: bool,
    scope_matches: bool,
    ce_currency_matches: bool,
    precision_matches: bool,
) -> ComparisonGate {
    if !currency_matches_scope {
        ComparisonGate::CurrencyMismatch
    } else if !scope_matches {
        ComparisonGate::ScopeMismatch
    } else if !ce_currency_matches {
        ComparisonGate::CurrencyMismatch
    } else if !precision_matches {
        ComparisonGate::PrecisionMismatch
    } else {
        ComparisonGate::Comparable
    }
}

#[cfg(inventory_verus)]
verus! {
/// A genuinely different scope never reaches the comparable branch: the real
/// executable `decide_comparison_gate` reports `ScopeMismatch`, which the
/// production `reconcile` maps to
/// `Reconciliation::Incomparable(IncomparableReason::ScopeMismatch)`.
pub proof fn different_scope_is_incomparable(scope_matches: bool)
    requires !scope_matches,
    ensures decide_comparison_gate(true, scope_matches, true, true)
        == ComparisonGate::ScopeMismatch,
{
    reveal(decide_comparison_gate_spec);
    assert(decide_comparison_gate_spec(true, scope_matches, true, true)
        == ComparisonGate::ScopeMismatch);
    assert(decide_comparison_gate(true, scope_matches, true, true)
        == ComparisonGate::ScopeMismatch);
}
}

#[cfg(inventory_verus)]
verus! {
pub closed spec fn decide_delta_spec(
    cur: i128,
    ce: i128,
    tolerance: i128,
) -> Result<DeltaDecision, DeltaError> {
    let exact_delta = cur as int - ce as int;
    if tolerance < 0 {
        Err(DeltaError::NegativeTolerance)
    } else if exact_delta < i128::MIN as int || exact_delta > i128::MAX as int {
        Err(DeltaError::Overflow)
    } else {
        Ok(DeltaDecision {
            delta: exact_delta as i128,
            within_tolerance: -(tolerance as int) <= exact_delta
                && exact_delta <= tolerance as int,
        })
    }
}

pub closed spec fn successful_delta_is_exact_spec(
    cur: i128,
    ce: i128,
    tolerance: i128,
    result: Result<DeltaDecision, DeltaError>,
) -> bool {
    match result {
        Ok(value) => delta_view(value) == cur as int - ce as int
            && within_tolerance_view(value) == (-(tolerance as int) <= cur as int - ce as int
                && cur as int - ce as int <= tolerance as int),
        Err(_) => false,
    }
}

pub proof fn equal_totals_zero_delta(cur: i128, tolerance: i128)
    requires tolerance >= 0,
    ensures match decide_delta(cur, cur, tolerance) {
        Ok(decision) => delta_view(decision) == 0int && within_tolerance_view(decision),
        Err(_) => false,
    },
{
    reveal(decide_delta_spec);
    assert(cur as int - cur as int == 0);
    assert(-(tolerance as int) <= 0 && 0 <= tolerance as int);
    assert(decide_delta_spec(cur, cur, tolerance).is_ok());
    let decided = decide_delta(cur, cur, tolerance);
    assert(decided == decide_delta_spec(cur, cur, tolerance));
    assert(decided == Ok(DeltaDecision { delta: 0, within_tolerance: true }));
    match decided {
        Ok(decision) => {
            assert(delta_view(decision) == 0int);
            assert(within_tolerance_view(decision));
        }
        Err(_) => {}
    }
}

pub proof fn successful_delta_projection(
    cur: i128,
    ce: i128,
    tolerance: i128,
)
    requires tolerance >= 0,
        (i128::MIN as int) <= (cur as int - ce as int)
            && (cur as int - ce as int) <= (i128::MAX as int),
    ensures match decide_delta(cur, ce, tolerance) {
        Ok(value) => delta_view(value) == cur as int - ce as int
            && within_tolerance_view(value) == (-(tolerance as int) <= cur as int - ce as int
                && cur as int - ce as int <= tolerance as int),
        Err(_) => false,
    },
{
    reveal(delta_view);
    reveal(within_tolerance_view);
    reveal(successful_delta_is_exact_spec);
    successful_delta_is_exact(cur, ce, tolerance);
}
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= left as int - right as int
        && left as int - right as int <= i128::MAX as int),
    result.is_some() ==> result.unwrap() as int == left as int - right as int,
))]
fn checked_delta(left: i128, right: i128) -> Option<i128> {
    left.checked_sub(right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (value != i128::MIN),
    result.is_some() ==> result.unwrap() as int == 0 - value as int,
))]
fn checked_negation(value: i128) -> Option<i128> {
    0_i128.checked_sub(value)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (delta as int >= negative_tolerance as int
        && delta as int <= tolerance as int),
))]
#[cfg_attr(flux, flux::sig(fn(delta: i128, negative_tolerance: i128, tolerance: i128) -> bool[negative_tolerance <= delta && delta <= tolerance]))]
fn within_tolerance(delta: i128, negative_tolerance: i128, tolerance: i128) -> bool {
    delta >= negative_tolerance && delta <= tolerance
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(cur: i128, ce: i128, tolerance: i128) -> Result<DeltaDecision, DeltaError>))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(decide_delta_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == decide_delta_spec(cur, ce, tolerance),
))]
pub fn decide_delta(cur: i128, ce: i128, tolerance: i128) -> Result<DeltaDecision, DeltaError> {
    if tolerance < 0 {
        return Err(DeltaError::NegativeTolerance);
    }
    let delta = match checked_delta(cur, ce) {
        Some(value) => value,
        None => return Err(DeltaError::Overflow),
    };
    let negative_tolerance = match checked_negation(tolerance) {
        Some(value) => value,
        None => return Err(DeltaError::Overflow),
    };
    let within_tolerance = within_tolerance(delta, negative_tolerance, tolerance);
    Ok(DeltaDecision {
        delta,
        within_tolerance,
    })
}

#[cfg(inventory_verus)]
verus! {
    pub proof fn negative_tolerance_is_rejected(cur: i128, ce: i128, tolerance: i128)
        requires tolerance < 0,
        ensures decide_delta(cur, ce, tolerance).is_err(),
    {
        reveal(decide_delta_spec);
        assert(decide_delta(cur, ce, tolerance).is_err());
    }

    pub proof fn out_of_range_subtraction_is_rejected(cur: i128, ce: i128, tolerance: i128)
        requires tolerance >= 0,
            (cur as int - ce as int) < (i128::MIN as int)
                || (cur as int - ce as int) > (i128::MAX as int),
        ensures decide_delta(cur, ce, tolerance).is_err(),
    {
        reveal(decide_delta_spec);
        assert(decide_delta(cur, ce, tolerance).is_err());
    }

    pub proof fn successful_delta_is_exact(cur: i128, ce: i128, tolerance: i128)
        requires tolerance >= 0,
            (i128::MIN as int) <= (cur as int - ce as int)
                && (cur as int - ce as int) <= (i128::MAX as int),
        ensures successful_delta_is_exact_spec(
            cur, ce, tolerance, decide_delta(cur, ce, tolerance),
        ),
    {
        reveal(decide_delta_spec);
        reveal(successful_delta_is_exact_spec);
        assert(successful_delta_is_exact_spec(
            cur, ce, tolerance, decide_delta(cur, ce, tolerance),
        ));
    }
}
