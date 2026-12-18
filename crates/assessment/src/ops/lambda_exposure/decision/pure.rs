#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub closed spec fn spec_inputs_within_limits(
        functions: int,
        calendar: int,
        input_limit: int,
        comparison_limit: int,
    ) -> bool {
        functions <= input_limit
            && calendar <= input_limit
            && (functions == 0 || calendar <= comparison_limit / functions)
    }

    pub closed spec fn spec_same_runtime(left: Seq<char>, right: Seq<char>) -> bool {
        left == right
    }

    pub closed spec fn spec_date_within_horizon(as_of: int, date: int, horizon_end: int) -> bool {
        as_of <= date && date <= horizon_end
    }

    pub closed spec fn spec_milestone_exposes_runtime(
        runtime_matches: bool,
        as_of: int,
        milestone_date: int,
        horizon_end: int,
    ) -> bool {
        runtime_matches && spec_date_within_horizon(as_of, milestone_date, horizon_end)
    }

    pub closed spec fn spec_horizon_end(as_of_julian: int, horizon_days: int) -> int {
        as_of_julian + horizon_days
    }

    pub closed spec fn spec_absence_asserted(
        is_complete: bool,
        has_unknowns: bool,
        no_exposures: bool,
    ) -> bool {
        is_complete && !has_unknowns && no_exposures
    }

    pub proof fn input_limit_inclusive_boundary() {
        assert(spec_inputs_within_limits(2, 2048, 4096, 4096));
        assert(!spec_inputs_within_limits(2, 2049, 4096, 4096));
        assert(spec_inputs_within_limits(4096, 0, 4096, 4096));
        assert(!spec_inputs_within_limits(4097, 0, 4096, 4096));
    }

    pub proof fn runtime_matching_distinguishes_equal_and_different_values() {
        assert(spec_same_runtime("python3.13"@, "python3.13"@));
        assert(!spec_same_runtime("python3.13"@, "provided.al2"@));
    }

    pub proof fn horizon_is_inclusive_at_both_ends() {
        assert(spec_date_within_horizon(100, 100, 101));
        assert(spec_date_within_horizon(100, 101, 101));
        assert(!spec_date_within_horizon(101, 100, 101));
        assert(!spec_date_within_horizon(100, 102, 101));
        assert(spec_milestone_exposes_runtime(true, 100, 101, 101));
        assert(!spec_milestone_exposes_runtime(false, 100, 101, 101));
    }

    pub proof fn unknown_or_incomplete_evidence_excludes_absence() {
        assert(!spec_absence_asserted(false, false, true));
        assert(!spec_absence_asserted(true, true, true));
        assert(!spec_absence_asserted(true, false, false));
        assert(spec_absence_asserted(true, false, true));
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec_same_runtime(left@, right@),
))]
pub(crate) fn same_runtime(left: &str, right: &str) -> bool {
    left == right
}

#[cfg_attr(flux, flux::sig(fn(
    functions: usize,
    calendar: usize,
    input_limit: usize,
    comparison_limit: usize,
) -> bool[
    functions <= input_limit
        && calendar <= input_limit
        && (functions == 0 || calendar <= comparison_limit / functions)
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec_inputs_within_limits(
        functions as int,
        calendar as int,
        input_limit as int,
        comparison_limit as int,
    ),
))]
pub(super) fn inputs_within_limits(
    functions: usize,
    calendar: usize,
    input_limit: usize,
    comparison_limit: usize,
) -> bool {
    functions <= input_limit
        && calendar <= input_limit
        && match comparison_limit.checked_div(functions) {
            Some(limit) => calendar <= limit,
            None => true,
        }
}

#[cfg_attr(flux, flux::sig(fn(
    runtime_matches: bool,
    as_of: i64,
    milestone_date: i64,
    horizon_end: i64,
) -> bool[runtime_matches && as_of <= milestone_date && milestone_date <= horizon_end]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec_milestone_exposes_runtime(
        runtime_matches,
        as_of as int,
        milestone_date as int,
        horizon_end as int,
    ),
))]
pub(crate) fn milestone_exposes_runtime(
    runtime_matches: bool,
    as_of: i64,
    milestone_date: i64,
    horizon_end: i64,
) -> bool {
    runtime_matches && date_within_horizon(as_of, milestone_date, horizon_end)
}

#[cfg_attr(flux, flux::sig(fn(start: i64, days: i64) -> Option<i64[start + days]>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if i64::MIN <= start as int + days as int <= i64::MAX {
        Some((start as int + days as int) as i64)
    } else {
        None
    },
))]
fn add_days(start: i64, days: i64) -> Option<i64> {
    start.checked_add(days)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result as int == spec_horizon_end(as_of_julian as int, horizon_days as int),
))]
pub(crate) fn horizon_end(as_of_julian: i32, horizon_days: u16) -> i64 {
    add_days(i64::from(as_of_julian), i64::from(horizon_days)).unwrap_or(i64::MAX)
}

#[cfg_attr(
    flux,
    flux::sig(fn(
        as_of: i64,
        date: i64,
        horizon_end: i64,
    ) -> bool[as_of <= date && date <= horizon_end])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec_date_within_horizon(as_of as int, date as int, horizon_end as int),
))]
pub(super) fn date_within_horizon(as_of: i64, date: i64, horizon_end: i64) -> bool {
    as_of <= date && date <= horizon_end
}

#[cfg_attr(flux, flux::sig(fn(
    coverage_complete: bool,
    has_unknowns: bool,
) -> u8[if has_unknowns { 2 } else if coverage_complete { 0 } else { 1 }]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if has_unknowns { 2u8 } else if coverage_complete { 0u8 } else { 1u8 },
))]
pub(super) fn report_status_code(coverage_complete: bool, has_unknowns: bool) -> u8 {
    if has_unknowns {
        2
    } else if coverage_complete {
        0
    } else {
        1
    }
}

#[cfg_attr(flux, flux::sig(fn(
    is_complete: bool,
    has_unknowns: bool,
    no_exposures: bool,
) -> bool[is_complete && !has_unknowns && no_exposures]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec_absence_asserted(is_complete, has_unknowns, no_exposures),
))]
pub(super) fn absence_asserted(
    is_complete: bool,
    has_unknowns: bool,
    no_exposures: bool,
) -> bool {
    is_complete && !has_unknowns && no_exposures
}
