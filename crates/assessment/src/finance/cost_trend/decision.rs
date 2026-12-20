#[cfg(inventory_verus)]
use std::cmp::Ordering;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(coverage: int))]
#[cfg_attr(not(inventory_verus), derive(Clone, Copy, Debug, PartialEq, Eq))]
pub enum PeriodCoverage {
    #[cfg_attr(flux, flux::variant(PeriodCoverage[COVERAGE_COMPLETE]))]
    Complete,
    #[cfg_attr(flux, flux::variant(PeriodCoverage[COVERAGE_PARTIAL]))]
    Partial,
    #[cfg_attr(flux, flux::variant(PeriodCoverage[COVERAGE_UNOBSERVED]))]
    Unobserved,
    #[cfg_attr(flux, flux::variant(PeriodCoverage[COVERAGE_MISSING]))]
    Missing,
}

#[cfg_attr(inventory_verus, verus_verify)]
pub const COVERAGE_COMPLETE: u8 = 0;
#[cfg_attr(inventory_verus, verus_verify)]
pub const COVERAGE_PARTIAL: u8 = 1;
#[cfg_attr(inventory_verus, verus_verify)]
pub const COVERAGE_UNOBSERVED: u8 = 2;
#[cfg_attr(inventory_verus, verus_verify)]
pub const COVERAGE_MISSING: u8 = 3;

#[cfg_attr(inventory_verus, verus_verify)]
pub const ARM_OBSERVED: u8 = 0;
#[cfg_attr(inventory_verus, verus_verify)]
pub const ARM_OBSERVED_ZERO: u8 = 1;
#[cfg_attr(inventory_verus, verus_verify)]
pub const ARM_GAP_PARTIAL: u8 = 2;
#[cfg_attr(inventory_verus, verus_verify)]
pub const ARM_GAP_UNOBSERVED: u8 = 3;
#[cfg_attr(inventory_verus, verus_verify)]
pub const ARM_GAP_MISSING: u8 = 4;
#[cfg_attr(inventory_verus, verus_verify)]
pub const ARM_CONFLICT: u8 = 5;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn point_value_arm_spec(coverage: u8, has_amount: bool) -> u8 {
        if coverage == COVERAGE_UNOBSERVED {
            if has_amount { ARM_CONFLICT } else { ARM_GAP_UNOBSERVED }
        } else if coverage == COVERAGE_MISSING {
            if has_amount { ARM_CONFLICT } else { ARM_GAP_MISSING }
        } else if has_amount {
            ARM_OBSERVED
        } else if coverage == COVERAGE_COMPLETE {
            ARM_OBSERVED_ZERO
        } else if coverage == COVERAGE_PARTIAL {
            ARM_GAP_PARTIAL
        } else {
            ARM_GAP_MISSING
        }
    }

    pub open spec fn coverage_code_spec(coverage: PeriodCoverage) -> u8 {
        match coverage {
            PeriodCoverage::Complete => COVERAGE_COMPLETE,
            PeriodCoverage::Partial => COVERAGE_PARTIAL,
            PeriodCoverage::Unobserved => COVERAGE_UNOBSERVED,
            PeriodCoverage::Missing => COVERAGE_MISSING,
        }
    }

    pub open spec fn period_order_code_spec(
        year_left: u16,
        month_left: u8,
        year_right: u16,
        month_right: u8,
    ) -> int {
        if year_left != year_right {
            if (year_left as int) < (year_right as int) { -1int } else { 1int }
        } else if (month_left as int) < (month_right as int) {
            -1int
        } else if (month_left as int) > (month_right as int) {
            1int
        } else {
            0int
        }
    }

    pub open spec fn period_linear(year: u16, month: u8) -> int {
        (year as int) * 12 + (month as int) - 1
    }

    pub open spec fn months_in_range(month: u8) -> bool {
        1 <= month as int && month as int <= 12
    }

    pub open spec fn period_ordering_spec(code: int) -> Ordering {
        if code < 0 { Ordering::Less } else if code > 0 { Ordering::Greater } else { Ordering::Equal }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == coverage_code_spec(coverage)))]
#[cfg_attr(flux, flux::sig(fn(coverage: PeriodCoverage[@c]) -> u8{v: c.coverage == v}))]
pub(super) fn coverage_code(coverage: PeriodCoverage) -> u8 {
    match coverage {
        PeriodCoverage::Complete => COVERAGE_COMPLETE,
        PeriodCoverage::Partial => COVERAGE_PARTIAL,
        PeriodCoverage::Unobserved => COVERAGE_UNOBSERVED,
        PeriodCoverage::Missing => COVERAGE_MISSING,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == point_value_arm_spec(coverage, has_amount)))]
#[cfg_attr(flux, flux::sig(fn(coverage: u8, has_amount: bool) -> u8[
    if coverage == COVERAGE_UNOBSERVED {
        if has_amount { ARM_CONFLICT } else { ARM_GAP_UNOBSERVED }
    } else if coverage == COVERAGE_MISSING {
        if has_amount { ARM_CONFLICT } else { ARM_GAP_MISSING }
    } else if has_amount { ARM_OBSERVED }
    else if coverage == COVERAGE_COMPLETE { ARM_OBSERVED_ZERO }
    else if coverage == COVERAGE_PARTIAL { ARM_GAP_PARTIAL }
    else { ARM_GAP_MISSING }
]))]
pub(super) fn point_value_arm(coverage: u8, has_amount: bool) -> u8 {
    if coverage == COVERAGE_UNOBSERVED {
        return if has_amount {
            ARM_CONFLICT
        } else {
            ARM_GAP_UNOBSERVED
        };
    }
    if coverage == COVERAGE_MISSING {
        return if has_amount {
            ARM_CONFLICT
        } else {
            ARM_GAP_MISSING
        };
    }
    if has_amount {
        return ARM_OBSERVED;
    }
    if coverage == COVERAGE_COMPLETE {
        return ARM_OBSERVED_ZERO;
    }
    if coverage == COVERAGE_PARTIAL {
        return ARM_GAP_PARTIAL;
    }
    ARM_GAP_MISSING
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == period_order_code_spec(year_left, month_left, year_right, month_right)))]
#[cfg_attr(flux, flux::sig(fn(year_left: u16, month_left: u8, year_right: u16, month_right: u8) -> i8[
    if year_left != year_right { if year_left < year_right { -1 } else { 1 } }
    else if month_left < month_right { -1 }
    else if month_left > month_right { 1 }
    else { 0 }
]))]
pub(super) fn period_order_code(
    year_left: u16,
    month_left: u8,
    year_right: u16,
    month_right: u8,
) -> i8 {
    if year_left != year_right {
        return if year_left < year_right { -1 } else { 1 };
    }
    if month_left != month_right {
        return if month_left < month_right { -1 } else { 1 };
    }
    0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(is_complete: bool, is_observed: bool, has_amount: bool) -> bool[
    is_observed && (is_complete || has_amount)
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == point_has_value_spec(is_complete, is_observed, has_amount),
))]
pub(super) fn point_has_value(is_complete: bool, is_observed: bool, has_amount: bool) -> bool {
    is_observed && (is_complete || has_amount)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(current_complete: bool, previous_complete: bool) -> bool[
    current_complete && previous_complete
]))]
#[cfg_attr(inventory_verus, verus_spec(allowed => ensures
    allowed == drift_allowed_spec(current_complete, previous_complete),
))]
pub(super) fn drift_allowed(current_complete: bool, previous_complete: bool) -> bool {
    current_complete && previous_complete
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> Option<i128>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= left as int + right as int <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int == left as int + right as int,
))]
pub(super) fn checked_add_units(left: i128, right: i128) -> Option<i128> {
    left.checked_add(right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> Option<i128>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= left as int - right as int <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int == left as int - right as int,
))]
pub(super) fn checked_sub_units(left: i128, right: i128) -> Option<i128> {
    left.checked_sub(right)
}

#[cfg(inventory_verus)]
verus! {
    pub closed spec fn point_has_value_spec(is_complete: bool, is_observed: bool, has_amount: bool) -> bool {
        is_observed && (is_complete || has_amount)
    }

    pub closed spec fn drift_allowed_spec(current_complete: bool, previous_complete: bool) -> bool {
        current_complete && previous_complete
    }
}
