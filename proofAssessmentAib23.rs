#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "crates/assessment/src/finance/bedrock_spend/core.rs"]
pub mod production_core;

#[path = "crates/assessment/src/finance/bedrock_spend/decision.rs"]
pub mod production_decision;

fn main() {}
