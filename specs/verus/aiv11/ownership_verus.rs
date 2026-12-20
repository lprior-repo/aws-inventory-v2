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

fn resolved_resource_enters_actual_owner_group() -> (membership: production::GroupMembership)
    ensures membership == production::GroupMembership::OwnerGroup,
{
    let membership = production::resource_group_membership(true, true);
    assert(membership == production::GroupMembership::OwnerGroup);
    membership
}

fn valid_missing_resource_evidence_enters_actual_unresolved_group() -> (membership: production::GroupMembership)
    ensures membership == production::GroupMembership::UnresolvedGroup,
{
    let membership = production::resource_group_membership(false, false);
    assert(membership == production::GroupMembership::UnresolvedGroup);
    membership
}

fn model_only_resolved_resource_enters_actual_unresolved_group() -> (membership: production::GroupMembership)
    ensures membership == production::GroupMembership::UnresolvedGroup,
{
    let membership = production::resource_group_membership(true, false);
    assert(membership == production::GroupMembership::UnresolvedGroup);
    membership
}

fn successful_replacement_publishes_actual_view() -> (published: bool)
    ensures published,
{
    let mut current = Option::Some(1u8);
    let result = production::replace_publication(&mut current, Result::Ok::<u8, u8>(2));
    assert(result.is_ok());
    assert(current == Option::Some(2u8));
    current.is_some()
}

fn rejected_replacement_clears_actual_publication() -> (published: bool)
    ensures !published,
{
    let mut current = Option::Some(1u8);
    let result = production::replace_publication(&mut current, Result::Err::<u8, u8>(9));
    assert(result.is_err());
    assert(current.is_none());
    current.is_some()
}

} // verus!

fn main() {}
