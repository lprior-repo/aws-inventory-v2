#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "crates/assessment/src/query/q05/decision.rs"]
pub mod production_decision;

#[cfg_attr(flux, flux::sig(fn(resource_exists: bool, duplicate: bool) -> u8[if duplicate { 2 } else if resource_exists { 0 } else { 1 }]))]
pub fn owner_route_code(resource_exists: bool, duplicate: bool) -> u8 {
    match production_decision::owner_route(resource_exists, duplicate) {
        production_decision::OwnerRoute::Attach => 0,
        production_decision::OwnerRoute::Unmatched => 1,
        production_decision::OwnerRoute::Duplicate => 2,
    }
}

#[cfg_attr(flux, flux::sig(fn(resource_exists: bool, selected_period: bool, duplicate: bool) -> u8[if !selected_period { 0 } else if !resource_exists { 1 } else if duplicate { 3 } else { 2 }]))]
pub fn cost_route_code(resource_exists: bool, selected_period: bool, duplicate: bool) -> u8 {
    match production_decision::cost_route(resource_exists, selected_period, duplicate) {
        production_decision::CostRoute::Ignore => 0,
        production_decision::CostRoute::Unmatched => 1,
        production_decision::CostRoute::Attach => 2,
        production_decision::CostRoute::Duplicate => 3,
    }
}

pub fn period_selected(candidate: &[u8; 7], selected: &[u8; 7]) -> bool {
    production_decision::period_selected(candidate, selected)
}

#[cfg_attr(flux, flux::sig(fn(left: u8, right: u8) -> bool[left == right]))]
pub fn period_byte_equal(left: u8, right: u8) -> bool {
    production_decision::period_byte_equal(left, right)
}

#[cfg_attr(flux, flux::sig(fn(year_nonzero: bool, month_tens: u8, month_ones: u8) -> bool[
    year_nonzero && ((month_tens == 48 && 49 <= month_ones && month_ones <= 57)
        || (month_tens == 49 && 48 <= month_ones && month_ones <= 50))
]))]
pub fn valid_period_core(year_nonzero: bool, month_tens: u8, month_ones: u8) -> bool {
    production_decision::valid_period_core(year_nonzero, month_tens, month_ones)
}

#[cfg(inventory_verus)]
mod verus_bridge {
    use super::production_decision;
    use vstd::prelude::*;

    verus! {
        fn owner_route_code(resource_exists: bool, duplicate: bool) -> (out: u8)
            ensures out == if duplicate { 2u8 } else if resource_exists { 0u8 } else { 1u8 }
        {
            match production_decision::owner_route(resource_exists, duplicate) {
                production_decision::OwnerRoute::Attach => 0,
                production_decision::OwnerRoute::Unmatched => 1,
                production_decision::OwnerRoute::Duplicate => 2,
            }
        }

        fn cost_route_code(
            resource_exists: bool,
            selected_period: bool,
            duplicate: bool,
        ) -> (out: u8)
            ensures out == if !selected_period { 0u8 } else if !resource_exists { 1u8 }
                else if duplicate { 3u8 } else { 2u8 }
        {
            match production_decision::cost_route(resource_exists, selected_period, duplicate) {
                production_decision::CostRoute::Ignore => 0,
                production_decision::CostRoute::Unmatched => 1,
                production_decision::CostRoute::Attach => 2,
                production_decision::CostRoute::Duplicate => 3,
            }
        }

        fn period_selected(candidate: &[u8; 7], selected: &[u8; 7]) -> (out: bool)
            ensures out == (candidate@[0] == selected@[0]
                && candidate@[1] == selected@[1]
                && candidate@[2] == selected@[2]
                && candidate@[3] == selected@[3]
                && candidate@[4] == selected@[4]
                && candidate@[5] == selected@[5]
                && candidate@[6] == selected@[6])
        {
            production_decision::period_selected(candidate, selected)
        }

        fn period_byte_equal(left: u8, right: u8) -> (out: bool)
            ensures out == (left == right)
        {
            production_decision::period_byte_equal(left, right)
        }

        fn valid_period_core(year_nonzero: bool, month_tens: u8, month_ones: u8) -> (out: bool)
            ensures out == (year_nonzero
                && ((month_tens == 48 && 49 <= month_ones && month_ones <= 57)
                    || (month_tens == 49 && 48 <= month_ones && month_ones <= 50)))
        {
            production_decision::valid_period_core(year_nonzero, month_tens, month_ones)
        }
    }
}

