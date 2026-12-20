#![allow(unexpected_cfgs)]

extern crate flux_core;

#[path = "../../../crates/assessment/src/maps/ownership/decision.rs"]
mod production;

fn resolved_resource_status_is_verified() -> production::OwnershipStatus {
    production::resource_owner_status(true, true)
}

fn absent_owner_evidence_remains_unknown() -> production::OwnershipStatus {
    production::resource_owner_status(false, false)
}

fn unresolved_resource_with_owner_candidate_remains_unknown() -> production::OwnershipStatus {
    production::resource_owner_status(false, true)
}

fn missing_positive_owner_does_not_retain_group() -> bool {
    production::retain_owner_group(false, false)
}

fn model_only_owner_does_not_retain_group() -> bool {
    production::retain_owner_group(true, true)
}

fn evidence_backed_empty_owner_is_retained() -> bool {
    production::retain_owner_group(true, false)
}

fn resolved_resource_uses_actual_owner_group_boundary() -> production::GroupMembership {
    production::resource_group_membership(true, true)
}

fn missing_resource_uses_actual_unresolved_group_boundary() -> production::GroupMembership {
    production::resource_group_membership(false, false)
}
