use vstd::prelude::*;

#[path = "../../../crates/assessment/src/maps/ownership/decision.rs"]
mod production;

verus! {

fn resolved_owner_is_groupable() -> (status: production::OwnershipStatus)
    ensures status == production::OwnershipStatus::VerifiedOwner,
{
    let status = production::resource_owner_status(true, true);
    assert(status == production::OwnershipStatus::VerifiedOwner);
    status
}

fn absent_evidence_is_unknown() -> (status: production::OwnershipStatus)
    ensures status == production::OwnershipStatus::Unknown,
{
    let status = production::resource_owner_status(false, false);
    assert(status == production::OwnershipStatus::Unknown);
    status
}

fn unresolved_candidate_is_unknown() -> (status: production::OwnershipStatus)
    ensures status == production::OwnershipStatus::Unknown,
{
    let status = production::resource_owner_status(false, true);
    assert(status == production::OwnershipStatus::Unknown);
    status
}

fn no_evidence_never_retains_empty_owner() -> (retain: bool)
    ensures !retain,
{
    let retain = production::retain_owner_group(false, false);
    assert(!retain);
    retain
}

fn model_only_never_retains_empty_owner() -> (retain: bool)
    ensures !retain,
{
    let retain = production::retain_owner_group(true, true);
    assert(!retain);
    retain
}

fn positive_owner_evidence_retains_empty_owner() -> (retain: bool)
    ensures retain,
{
    let retain = production::retain_owner_group(true, false);
    assert(retain);
    retain
}

} // verus!

fn main() {}
