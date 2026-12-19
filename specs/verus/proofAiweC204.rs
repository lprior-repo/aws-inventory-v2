#![feature(proc_macro_hygiene)]

// Production parity harness: wec204.rs includes wec204/proofs.rs under
// inventory_verus. Those witnesses call the executable classify and
// threshold_classification functions through branch contracts on those same
// functions; this file contains no copied classifier or duplicate witness model.
#[path = "../../crates/assessment/src/waste/wec204.rs"]
mod wec204;

fn main() {}
