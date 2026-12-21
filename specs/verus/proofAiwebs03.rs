#![feature(proc_macro_hygiene)]

// Verify the production module itself. Its cfg(inventory_verus) proof module
// contains the deployed witnesses and adverse-case theorems; keeping them here
// as a second copy would allow the artifact and the Rust core to drift apart.
#[path = "../../crates/assessment/src/waste/webs03.rs"]
mod webs03;

use vstd::prelude::*;

verus! {

fn main() {
}

} // verus!
