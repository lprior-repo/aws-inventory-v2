#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::refined_by(state: int))]
pub enum CostConclusion {
    #[cfg_attr(flux, flux::variant(CostConclusion[0]))]
    NoCharge,
    #[cfg_attr(flux, flux::variant(CostConclusion[1]))]
    Estimated,
    #[cfg_attr(flux, flux::variant(CostConclusion[2]))]
    Unknown,
}

#[cfg(inventory_verus)]
verus! {

    pub closed spec fn estimate_admitted_spec(
        coverage_complete: bool,
        provenance_present: bool,
        scope_is_eks: bool,
        scope_identity_matches: bool,
        query_region_matches: bool,
        index_region_matches: bool,
        period_valid: bool,
    ) -> bool {
        coverage_complete && provenance_present && scope_is_eks && scope_identity_matches
            && query_region_matches && index_region_matches && period_valid
    }

    pub closed spec fn assessment_decision_spec(
        admitted: bool,
        support_overlaps: bool,
        rate_usable: bool,
    ) -> CostConclusion {
        if admitted && support_overlaps && rate_usable { CostConclusion::Estimated }
        else if admitted && !support_overlaps { CostConclusion::NoCharge }
        else { CostConclusion::Unknown }
    }

    pub(crate) proof fn production_outcome_requires_admission_overlap_and_rate()
        ensures assessment_decision_spec(true, true, true) == CostConclusion::Estimated
            && assessment_decision_spec(false, true, true) == CostConclusion::Unknown
            && assessment_decision_spec(true, true, false) == CostConclusion::Unknown
            && assessment_decision_spec(true, false, true) == CostConclusion::NoCharge,
    {
        reveal(assessment_decision_spec);
        assert(assessment_decision_spec(true, true, true) == CostConclusion::Estimated);
        assert(assessment_decision_spec(false, true, true) == CostConclusion::Unknown);
        assert(assessment_decision_spec(true, true, false) == CostConclusion::Unknown);
        assert(assessment_decision_spec(true, false, true) == CostConclusion::NoCharge);
    }

    pub(crate) proof fn admitted_scope_requirements_are_conjunctive()
        ensures estimate_admitted_spec(true, true, true, true, true, true, true)
            && !estimate_admitted_spec(false, true, true, true, true, true, true)
            && !estimate_admitted_spec(true, true, false, true, true, true, true)
            && !estimate_admitted_spec(true, true, true, false, true, true, true)
            && !estimate_admitted_spec(true, true, true, true, false, true, true)
            && !estimate_admitted_spec(true, true, true, true, true, false, true)
            && !estimate_admitted_spec(true, true, true, true, true, true, false),
    {
        reveal(estimate_admitted_spec);
        assert(estimate_admitted_spec(true, true, true, true, true, true, true));
        assert(!estimate_admitted_spec(false, true, true, true, true, true, true));
        assert(!estimate_admitted_spec(true, true, false, true, true, true, true));
        assert(!estimate_admitted_spec(true, true, true, false, true, true, true));
        assert(!estimate_admitted_spec(true, true, true, true, false, true, true));
        assert(!estimate_admitted_spec(true, true, true, true, true, false, true));
        assert(!estimate_admitted_spec(true, true, true, true, true, true, false));
    }

    pub closed spec fn scaled_hours_spec(millis: i64) -> Option<i128> {
        if millis <= 0 {
            None
        } else {
            let numerator = millis as int * 10_000_000_000;
            if numerator > i128::MAX as int || numerator % 3_600_000 != 0 {
                None
            } else {
                Some((numerator / 3_600_000) as i128)
            }
        }
    }

    pub closed spec fn intersection_spec(
        period_start: i64,
        period_end: i64,
        support_start: i64,
        support_end: i64,
    ) -> Option<MillisecondInterval> {
        let start = if period_start > support_start { period_start } else { support_start };
        let end = if period_end < support_end { period_end } else { support_end };
        if period_start >= period_end || support_start >= support_end || start >= end {
            None
        } else {
            Some(MillisecondInterval { start, end })
        }
    }
    pub closed spec fn intersection_start(period_start: i64, support_start: i64) -> i64 {
        if period_start > support_start { period_start } else { support_start }
    }
    pub closed spec fn intersection_end(period_end: i64, support_end: i64) -> i64 {
        if period_end < support_end { period_end } else { support_end }
    }

    pub closed spec fn interval_start(interval: MillisecondInterval) -> i64 {
        interval.start
    }

    pub closed spec fn interval_end(interval: MillisecondInterval) -> i64 {
        interval.end
    }

    pub closed spec fn intersection_result(
        period_start: i64,
        period_end: i64,
        support_start: i64,
        support_end: i64,
        result: Option<MillisecondInterval>,
    ) -> bool {
        match result {
            Some(interval) => period_start < period_end && support_start < support_end
                && interval_start(interval) == intersection_start(period_start, support_start)
                && interval_end(interval) == intersection_end(period_end, support_end)
                && interval_start(interval) < interval_end(interval),
            None => period_start >= period_end || support_start >= support_end
                || intersection_start(period_start, support_start)
                    >= intersection_end(period_end, support_end),
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == estimate_admitted_spec(
        coverage_complete, provenance_present, scope_is_eks, scope_identity_matches,
        query_region_matches, index_region_matches, period_valid,
    ),
))]
#[cfg_attr(flux, flux::sig(fn(
    coverage_complete: bool,
    provenance_present: bool,
    scope_is_eks: bool,
    scope_identity_matches: bool,
    query_region_matches: bool,
    index_region_matches: bool,
    period_valid: bool,
) -> bool[
    coverage_complete && provenance_present && scope_is_eks && scope_identity_matches
        && query_region_matches && index_region_matches && period_valid
]))]
pub(crate) fn estimate_admitted(
    coverage_complete: bool,
    provenance_present: bool,
    scope_is_eks: bool,
    scope_identity_matches: bool,
    query_region_matches: bool,
    index_region_matches: bool,
    period_valid: bool,
) -> bool {
    coverage_complete
        && provenance_present
        && scope_is_eks
        && scope_identity_matches
        && query_region_matches
        && index_region_matches
        && period_valid
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == assessment_decision_spec(admitted, support_overlaps, rate_usable),
))]
pub(crate) fn assessment_decision(
    admitted: bool,
    support_overlaps: bool,
    rate_usable: bool,
) -> CostConclusion {
    if admitted && support_overlaps && rate_usable {
        CostConclusion::Estimated
    } else if admitted && !support_overlaps {
        CostConclusion::NoCharge
    } else {
        CostConclusion::Unknown
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MillisecondInterval {
    pub(crate) start: i64,
    pub(crate) end: i64,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Some(interval) => match intersection_spec(period_start, period_end, support_start, support_end) {
            Some(expected) => interval_start(interval) == interval_start(expected)
                && interval_end(interval) == interval_end(expected),
            None => false,
        },
        None => intersection_spec(period_start, period_end, support_start, support_end).is_none(),
    },
))]
pub(crate) fn intersect(
    period_start: i64,
    period_end: i64,
    support_start: i64,
    support_end: i64,
) -> Option<MillisecondInterval> {
    let start = period_start.max(support_start);
    let end = period_end.min(support_end);
    if period_start >= period_end || support_start >= support_end || start >= end {
        None
    } else {
        Some(MillisecondInterval { start, end })
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == scaled_hours_spec(millis),
))]
pub(crate) fn scaled_hours(millis: i64) -> Option<i128> {
    if millis <= 0 {
        return None;
    }
    let numerator = i128::from(millis).checked_mul(10_000_000_000)?;
    let denominator = 3_600_000_i128;
    if numerator % denominator != 0 {
        return None;
    }
    numerator.checked_div(denominator)
}

#[cfg(inventory_verus)]
verus! {
    pub(crate) proof fn scaled_hours_result_is_exact(millis: i64)
        ensures match scaled_hours_spec(millis) {
            Some(units) => millis > 0 && units * 3_600_000 == millis as int * 10_000_000_000,
            None => millis <= 0
                || millis as int * 10_000_000_000 > i128::MAX as int
                || (millis as int * 10_000_000_000) / 3_600_000 > i128::MAX as int
                || (millis as int * 10_000_000_000) % 3_600_000 != 0,
        },
    {
        reveal(scaled_hours_spec);
        if millis > 0 {
            assert(millis as int * 10_000_000_000 > i128::MAX as int
                || (millis as int * 10_000_000_000) / 3_600_000 <= i128::MAX as int);
        }
        match scaled_hours_spec(millis) {
            Some(units) => {
                let numerator = millis as int * 10_000_000_000;
                let denominator = 3_600_000int;
                assert(numerator > 0);
                assert(denominator > 0);
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod(numerator, denominator);
                vstd::arithmetic::div_mod::lemma_mod_bound(numerator, denominator);
                assert(numerator == denominator * (numerator / denominator) + numerator % denominator);
                assert(numerator % denominator == 0);
                let quotient = numerator / denominator;
                assert(numerator == denominator * quotient + numerator % denominator);
                assert(quotient * denominator + numerator % denominator == numerator);
                assert(quotient * denominator == numerator);
                assert(i128::MIN as int <= quotient <= i128::MAX as int);
                assert((quotient as i128) as int == quotient);
                assert(units == quotient as i128);
                assert(units as int == quotient);
                assert(quotient * denominator == numerator);
                assert(units as int * denominator == numerator);
            }
            None => {},
        }
    }

    pub(crate) proof fn intersection_is_exact_half_open(
        period_start: i64,
        period_end: i64,
        support_start: i64,
        support_end: i64,
    )
        requires period_start >= 0 && period_end >= 0 && support_start >= 0 && support_end >= 0,
        ensures intersection_result(
            period_start,
            period_end,
            support_start,
            support_end,
            intersection_spec(period_start, period_end, support_start, support_end),
        ),
    {
        let result = intersection_spec(period_start, period_end, support_start, support_end);
        match result {
            Some(interval) => {
                assert(interval.start == if period_start > support_start { period_start } else { support_start });
                assert(interval.end == if period_end < support_end { period_end } else { support_end });
                assert(interval.start < interval.end);
            }
            None => {
                assert(period_start >= period_end || support_start >= support_end
                    || (if period_start > support_start { period_start } else { support_start })
                        >= (if period_end < support_end { period_end } else { support_end }));
            }
        }
    }
}
