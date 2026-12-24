#![feature(proc_macro_hygiene)]
#[cfg(inventory_verus)]
#[path = "../../crates/assessment/src/waste/webs05.rs"]
mod webs05;

use vstd::prelude::*;

verus! {

fn deployed_checked_multiply_has_exact_result(quantity: i128, rate: i128)
    requires
        webs05::checked_product_fits(quantity, rate),
{
    let result = webs05::checked_monthly_micros(quantity, rate);
    assert(result.is_some());
    match result {
        Some(value) => assert(value as int == quantity as int * rate as int),
        None => assert(false),
    }
}

fn deployed_checked_multiply_accepts_known_priced_volume() {
    let result = webs05::checked_monthly_micros(40, 8_000);
    assert(result == Some(320_000));
}

fn deployed_checked_multiply_rejects_overflow() {
    let result = webs05::checked_monthly_micros(i128::MAX, 2);
    assert(result.is_none());
}

}
