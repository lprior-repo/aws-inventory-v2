#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "crates/assessment/src/maps/compute/decision.rs"]
mod production;

#[cfg(inventory_verus)]
verus! {
    proof fn explicit_compute_attachment_claim_requires_the_relation_and_compute_endpoints() {
        assert(production::compute_attachment_claim_spec(
            "attached-to",
            "aws::ec2::instance",
            "aws::ec2::volume",
        ));
        assert(!production::compute_attachment_claim_spec(
            "references",
            "aws::ec2::instance",
            "aws::ec2::volume",
        ));
        assert(!production::compute_attachment_claim_spec(
            "attached-to",
            "aws::ec2::instance",
            "aws::ec2::subnet",
        ));
    }

    proof fn same_identity_different_scope_is_never_compatible() {
        assert(!production::same_scope_spec(
            "123456789012", "us-east-1", "210987654321", "us-east-1",
        ));
        assert(!production::same_scope_spec(
            "123456789012", "us-east-1", "123456789012", "us-west-2",
        ));
    }
}
