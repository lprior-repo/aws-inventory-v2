#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "../../crates/assessment/src/snapshot/s15/decision.rs"]
pub mod decision;
