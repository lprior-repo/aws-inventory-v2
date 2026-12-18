#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) const SELECTED: u8 = 0;
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) const UNAVAILABLE: u8 = 1;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn selection_code_spec(present: bool) -> u8 {
        if present { 0 } else { 1 }
    }

    pub open spec fn publish_code_spec(complete: bool) -> u8 {
        if complete { 0 } else { 1 }
    }

    pub open spec fn presentation_is_green_spec(has_sections: bool, all_green: bool) -> bool {
        has_sections && all_green
    }
}

#[cfg_attr(
    flux,
    flux::sig(fn(present: bool) -> u8[if present { SELECTED } else { UNAVAILABLE }])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == selection_code_spec(present)))]
pub(crate) fn selection_code(present: bool) -> u8 {
    if present { SELECTED } else { UNAVAILABLE }
}

#[cfg_attr(
    flux,
    flux::sig(fn(has_sections: bool, all_green: bool) -> bool[has_sections && all_green])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == presentation_is_green_spec(has_sections, all_green),
))]
pub(crate) fn presentation_is_green(has_sections: bool, all_green: bool) -> bool {
    has_sections && all_green
}

#[cfg_attr(
    flux,
    flux::sig(
        fn(selected: &strg Vec<T>[@before], section: T) -> u8[SELECTED]
        ensures selected: Vec<T>[{ len: before.len + 1 }]
    )
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == selection_code_spec(true),
    final(selected)@ == old(selected)@.push(section),
))]
pub(crate) fn stage_selected<T>(selected: &mut Vec<T>, section: T) -> u8 {
    selected.push(section);
    selection_code(true)
}

#[cfg_attr(
    flux,
    flux::sig(
        fn(selected: &strg Vec<T>[@before], code: u8) -> u8[if code == SELECTED { SELECTED } else { UNAVAILABLE }]
        ensures selected: Vec<T>[{ len: if code == SELECTED { before.len } else { 0 } }]
    )
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == publish_code_spec(code == SELECTED),
    (result == SELECTED) ==> final(selected)@ == old(selected)@,
    (result == UNAVAILABLE) ==> final(selected)@ == Seq::empty(),
))]
pub(crate) fn publish_selected<T>(selected: &mut Vec<T>, code: u8) -> u8 {
    if code == SELECTED {
        SELECTED
    } else {
        *selected = Vec::new();
        UNAVAILABLE
    }
}
