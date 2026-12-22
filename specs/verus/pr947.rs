#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "../../src/command_bounds.rs"]
mod command_bounds;

#[cfg(inventory_verus)]
verus! {

fn admits_exact_input_limit(limit: u64) {
    let accepted = command_bounds::input_size_allowed(limit, limit);
    assert(accepted);
}

fn rejects_one_byte_over_limit(limit: u64)
    requires
        limit < u64::MAX,
{
    let accepted = command_bounds::input_size_allowed(limit + 1, limit);
    assert(!accepted);
}

fn rejects_after_budget_exhaustion(current: usize, limit: usize)
    requires
        current <= limit,
{
    let rejected = command_bounds::additional_count_allowed(current, limit - current + 1, limit);
    assert(!rejected);
}

fn rejection_allows_fresh_input(limit: u64)
    requires
        limit < u64::MAX,
{
    let rejected = command_bounds::input_size_allowed(limit + 1, limit);
    let recovered = command_bounds::input_size_allowed(0, limit);
    assert(!rejected);
    assert(recovered);
}

}

fn main() {}
