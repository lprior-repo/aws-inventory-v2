#![feature(proc_macro_hygiene)]
#![crate_type = "lib"]
#[path = "../../crates/assessment/src/prices/p07/decision.rs"]
mod decision;
#[path = "../../crates/assessment/src/prices/p07/verus_proofs.rs"]
mod verus_proofs;
use decision::usage_hours_scaled;
use vstd::prelude::*;
