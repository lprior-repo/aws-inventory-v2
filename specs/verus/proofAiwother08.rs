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

fn witness_conflicting_actionable_is_conflicting_evidence() {
    let result = conflict_outcome(true, true);
    assert(result == Some(Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)));
}

fn witness_conflicting_not_actionable_is_silent() {
    let result = conflict_outcome(true, false);
    assert(result == Some(Classification::NotEligible));
}

fn witness_agreeing_records_defer_to_the_first_record() {
    let result = conflict_outcome(false, true);
    assert(result.is_none());
}

fn witness_overlay_copies_the_supplied_reason_onto_a_finding() {
    let result = overlay(Classification::Finding, Some(NotAssessedReason::OwnerExempt));
    assert(result == Classification::NotAssessed(NotAssessedReason::OwnerExempt));
}

fn witness_exempt_owner_excludes_the_stack() {
    let result = owner_outcome(OwnerEvidence::Complete { exempt: true });
    assert(result == Some(NotAssessedReason::OwnerExempt));
}

fn witness_clear_owner_does_not_exclude_the_stack() {
    let result = owner_outcome(OwnerEvidence::Complete { exempt: false });
    assert(result.is_none());
}

fn witness_incomplete_owner_inventory_excludes_the_stack() {
    let result = inventory_outcome(
        true,
        InventoryCompleteness::Complete,
        OwnerEvidence::Incomplete,
    );
    assert(result == Some(NotAssessedReason::IncompleteStackOwnerInventory));
}

fn witness_out_of_scope_resource_is_wrong_scope() {
    let result = inventory_outcome(
        false,
        InventoryCompleteness::Complete,
        OwnerEvidence::Complete { exempt: false },
    );
    assert(result == Some(NotAssessedReason::WrongScope));
}

fn witness_missing_resource_inventory_precedes_owner_exemption() {
    let result = inventory_outcome(
        true,
        InventoryCompleteness::Missing,
        OwnerEvidence::Complete { exempt: true },
    );
    assert(result == Some(NotAssessedReason::MissingStackResourceInventory));
}

fn witness_overlay_leaves_non_findings_alone() {
    let result = overlay(Classification::Retained, Some(NotAssessedReason::OwnerExempt));
    assert(result == Classification::Retained);
}

fn main() {
}

}
