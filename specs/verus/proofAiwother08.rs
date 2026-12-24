#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wother08.rs"]
mod wother08;

use vstd::prelude::verus_spec;
use vstd::prelude::*;
use wother08::*;

verus! {

fn witness_expiry_exactly_at_cutoff_is_passed() {
    let cutoff = 1_999_913_600i128;
    let passed = wother08::flux_core::expiry_passed(cutoff, cutoff);
    assert(passed);
}

fn witness_expiry_one_second_after_cutoff_is_not_passed() {
    let cutoff = 1_999_913_600i128;
    let passed = wother08::flux_core::expiry_passed(cutoff + 1, cutoff);
    assert(!passed);
}

fn witness_cleanup_requires_no_retention_protection() {
    let unprotected = wother08::flux_core::cleanup_is_allowed(false);
    let protected = wother08::flux_core::cleanup_is_allowed(true);
    assert(unprotected);
    assert(!protected);
}

fn main() {
}

}
