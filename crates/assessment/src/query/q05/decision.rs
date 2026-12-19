#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OwnerRoute {
    #[cfg_attr(flux, flux::variant(OwnerRoute[0]))]
    Attach,
    #[cfg_attr(flux, flux::variant(OwnerRoute[1]))]
    Unmatched,
    #[cfg_attr(flux, flux::variant(OwnerRoute[2]))]
    Duplicate,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(resource_exists: bool, duplicate: bool) -> OwnerRoute[if duplicate { 2 } else if resource_exists { 0 } else { 1 }]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if duplicate { OwnerRoute::Duplicate }
        else if resource_exists { OwnerRoute::Attach }
        else { OwnerRoute::Unmatched },
))]
pub(super) fn owner_route(resource_exists: bool, duplicate: bool) -> OwnerRoute {
    if duplicate {
        OwnerRoute::Duplicate
    } else if resource_exists {
        OwnerRoute::Attach
    } else {
        OwnerRoute::Unmatched
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CostRoute {
    #[cfg_attr(flux, flux::variant(CostRoute[0]))]
    Ignore,
    #[cfg_attr(flux, flux::variant(CostRoute[1]))]
    Unmatched,
    #[cfg_attr(flux, flux::variant(CostRoute[2]))]
    Attach,
    #[cfg_attr(flux, flux::variant(CostRoute[3]))]
    Duplicate,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(resource_exists: bool, selected_period: bool, duplicate: bool) -> CostRoute[if !selected_period { 0 } else if !resource_exists { 1 } else if duplicate { 3 } else { 2 }]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if !selected_period { CostRoute::Ignore }
        else if !resource_exists { CostRoute::Unmatched }
        else if duplicate { CostRoute::Duplicate }
        else { CostRoute::Attach },
))]
pub(super) fn cost_route(
    resource_exists: bool,
    selected_period: bool,
    duplicate: bool,
) -> CostRoute {
    if !selected_period {
        CostRoute::Ignore
    } else if !resource_exists {
        CostRoute::Unmatched
    } else if duplicate {
        CostRoute::Duplicate
    } else {
        CostRoute::Attach
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (candidate@[0] == selected@[0]
        && candidate@[1] == selected@[1]
        && candidate@[2] == selected@[2]
        && candidate@[3] == selected@[3]
        && candidate@[4] == selected@[4]
        && candidate@[5] == selected@[5]
        && candidate@[6] == selected@[6]),
))]
pub(super) fn period_selected(candidate: &[u8; 7], selected: &[u8; 7]) -> bool {
    let &[left0, left1, left2, left3, left4, left5, left6] = candidate;
    let &[right0, right1, right2, right3, right4, right5, right6] = selected;
    period_byte_equal(left0, right0)
        && period_byte_equal(left1, right1)
        && period_byte_equal(left2, right2)
        && period_byte_equal(left3, right3)
        && period_byte_equal(left4, right4)
        && period_byte_equal(left5, right5)
        && period_byte_equal(left6, right6)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(left: u8, right: u8) -> bool[left == right]))]
#[cfg_attr(inventory_verus, verus_spec(equal => ensures equal == (left == right)))]
pub(super) fn period_byte_equal(left: u8, right: u8) -> bool {
    left == right
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(year_nonzero: bool, month_tens: u8, month_ones: u8) -> bool[
    year_nonzero && ((month_tens == 48 && 49 <= month_ones && month_ones <= 57)
        || (month_tens == 49 && 48 <= month_ones && month_ones <= 50))
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (year_nonzero
        && ((month_tens == 48 && 49 <= month_ones && month_ones <= 57)
            || (month_tens == 49 && 48 <= month_ones && month_ones <= 50))),
))]
pub(super) fn valid_period_core(year_nonzero: bool, month_tens: u8, month_ones: u8) -> bool {
    year_nonzero
        && matches!(
            (month_tens, month_ones),
            (b'0', b'1')
                | (b'0', b'2')
                | (b'0', b'3')
                | (b'0', b'4')
                | (b'0', b'5')
                | (b'0', b'6')
                | (b'0', b'7')
                | (b'0', b'8')
                | (b'0', b'9')
                | (b'1', b'0')
                | (b'1', b'1')
                | (b'1', b'2')
        )
}

#[cfg(test)]
mod tests {
    use super::{
        CostRoute, OwnerRoute, cost_route, owner_route, period_selected, valid_period_core,
    };

    #[test]
    fn routes_preserve_period_and_join_cardinality() {
        assert_eq!(owner_route(true, false), OwnerRoute::Attach);
        assert_eq!(owner_route(false, false), OwnerRoute::Unmatched);
        assert_eq!(owner_route(true, true), OwnerRoute::Duplicate);
        assert_eq!(cost_route(true, true, false), CostRoute::Attach);
        assert_eq!(cost_route(false, true, false), CostRoute::Unmatched);
        assert_eq!(cost_route(true, false, false), CostRoute::Ignore);
        assert_eq!(cost_route(true, true, true), CostRoute::Duplicate);
        assert!(period_selected(b"2026-01", b"2026-01"));
        assert!(!period_selected(b"2026-02", b"2026-01"));
    }

    #[test]
    fn period_core_enforces_nonzero_year_and_calendar_month() {
        assert!(valid_period_core(true, b'0', b'1'));
        assert!(valid_period_core(true, b'1', b'2'));
        assert!(!valid_period_core(false, b'0', b'1'));
        assert!(!valid_period_core(true, b'0', b'0'));
        assert!(!valid_period_core(true, b'1', b'3'));
    }
}
