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

fn deployed_publication_gate_accepts_only_exact_identity() {
    let exact = webs05::flux_core::publication_gate_allows_exact_identity(
        true,
        b"vol-A",
        b"vol-A",
        b"ebs.stopped_instance_retention",
        b"ebs.stopped_instance_retention",
        b"v1",
        b"v1",
        17,
        17,
        b"reference-A",
        b"reference-A",
        1234,
        1234,
        true,
    );
    assert(exact);

    assert(!webs05::flux_core::publication_gate_allows_exact_identity(
        false, b"vol-A", b"vol-A", b"ebs.stopped_instance_retention",
        b"ebs.stopped_instance_retention", b"v1", b"v1", 17, 17,
        b"reference-A", b"reference-A", 1234, 1234, true,
    ));
    assert(!webs05::flux_core::publication_gate_allows_exact_identity(
        true, b"vol-A", b"vol-B", b"ebs.stopped_instance_retention",
        b"ebs.stopped_instance_retention", b"v1", b"v1", 17, 17,
        b"reference-A", b"reference-A", 1234, 1234, true,
    ));
    assert(!webs05::flux_core::publication_gate_allows_exact_identity(
        true, b"vol-A", b"vol-A", b"ebs.stopped_instance_retention",
        b"other.rule", b"v1", b"v1", 17, 17,
        b"reference-A", b"reference-A", 1234, 1234, true,
    ));
    assert(!webs05::flux_core::publication_gate_allows_exact_identity(
        true, b"vol-A", b"vol-A", b"ebs.stopped_instance_retention",
        b"ebs.stopped_instance_retention", b"v1", b"v2", 17, 17,
        b"reference-A", b"reference-A", 1234, 1234, true,
    ));
    assert(!webs05::flux_core::publication_gate_allows_exact_identity(
        true, b"vol-A", b"vol-A", b"ebs.stopped_instance_retention",
        b"ebs.stopped_instance_retention", b"v1", b"v1", 17, 18,
        b"reference-A", b"reference-A", 1234, 1234, true,
    ));
    assert(!webs05::flux_core::publication_gate_allows_exact_identity(
        true, b"vol-A", b"vol-A", b"ebs.stopped_instance_retention",
        b"ebs.stopped_instance_retention", b"v1", b"v1", 17, 17,
        b"reference-A", b"reference-B", 1234, 1234, true,
    ));
    assert(!webs05::flux_core::publication_gate_allows_exact_identity(
        true, b"vol-A", b"vol-A", b"ebs.stopped_instance_retention",
        b"ebs.stopped_instance_retention", b"v1", b"v1", 17, 17,
        b"reference-A", b"reference-A", 1234, 1235, true,
    ));
    assert(!webs05::flux_core::publication_gate_allows_exact_identity(
        true, b"vol-A", b"vol-A", b"ebs.stopped_instance_retention",
        b"ebs.stopped_instance_retention", b"v1", b"v1", 17, 17,
        b"reference-A", b"reference-A", 1234, 1234, false,
    ));
}

}
