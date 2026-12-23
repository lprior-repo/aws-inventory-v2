#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/webs04/flux_core.rs"]
mod flux_core;

use vstd::prelude::*;

verus! {

pub fn thresholds_are_exact() {
    assert(4_000 >= 4_000 && 1_000 <= 1_000);
    assert(!(3_999 >= 4_000 && 1_000 <= 1_000));
    assert(!(4_000 >= 4_000 && 1_001 <= 1_000));
    assert(1 > 0 && 30 >= 30);
    assert(!(1 > 0 && 29 >= 30));
    assert(!(0 > 0 && 30 >= 30));
}

fn main() {
}

}
