#[cfg(inventory_verus)]
use vstd::prelude::*;

pub const OPERATIONAL_ASSIGNED: u8 = 0;
pub const OPERATIONAL_UNOWNED: u8 = 1;
pub const OPERATIONAL_UNKNOWN: u8 = 2;
pub const OPERATIONAL_CONFLICTING: u8 = 3;
pub const OPERATIONAL_NOT_ASSIGNED: u8 = 4;

pub const COVERAGE_KNOWN: u8 = 0;
pub const COVERAGE_INFERRED: u8 = 1;
pub const COVERAGE_CONFLICTING: u8 = 2;
pub const COVERAGE_UNMAPPED: u8 = 3;
pub const COVERAGE_UNAVAILABLE: u8 = 4;
pub const COVERAGE_NOT_ASSIGNED: u8 = 5;

#[cfg_attr(flux, flux::sig(fn(status: u8, direct: bool) -> u8{v: v <= 5}))]
#[cfg_attr(inventory_verus, verus_verify(dual_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if status == 0u8 {
        if direct { 0u8 } else { 1u8 }
    } else if status == 1u8 {
        3u8
    } else if status == 3u8 {
        2u8
    } else if status == 2u8 {
        4u8
    } else if status == 4u8 {
        5u8
    } else {
        4u8
    },
))]
pub fn coverage_class_code(status: u8, direct: bool) -> u8 {
    if status == 0 {
        if direct { 0 } else { 1 }
    } else if status == 1 {
        3
    } else if status == 3 {
        2
    } else if status == 2 {
        4
    } else if status == 4 {
        5
    } else {
        4
    }
}

#[cfg_attr(flux, flux::sig(fn(eligible: bool, deployed: bool) -> bool[eligible && deployed]))]
#[cfg_attr(inventory_verus, verus_verify(dual_spec))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (eligible && deployed),
))]
pub fn coverage_denominator_admitted(eligible: bool, deployed: bool) -> bool {
    eligible && deployed
}

#[cfg_attr(flux, flux::sig(fn(class: u8) -> bool[class == 0 || class == 1]))]
#[cfg_attr(inventory_verus, verus_verify(dual_spec))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (class == 0u8 || class == 1u8),
))]
pub fn coverage_team_group_admitted(class: u8) -> bool {
    class == 0 || class == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_and_not_assigned_remain_distinct_from_unmapped() {
        assert_eq!(
            coverage_class_code(OPERATIONAL_UNKNOWN, false),
            COVERAGE_UNAVAILABLE
        );
        assert_eq!(
            coverage_class_code(OPERATIONAL_NOT_ASSIGNED, false),
            COVERAGE_NOT_ASSIGNED
        );
        assert_eq!(
            coverage_class_code(OPERATIONAL_UNOWNED, false),
            COVERAGE_UNMAPPED
        );
    }
}
