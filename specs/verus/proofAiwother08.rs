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

fn witness_exempt_owner_overlays_a_finding() {
    let result = overlay(Classification::Finding, Some(NotAssessedReason::OwnerExempt));
    assert(result == Classification::NotAssessed(NotAssessedReason::OwnerExempt));
}

fn witness_wrong_scope_overlays_a_finding() {
    let result = overlay(Classification::Finding, Some(NotAssessedReason::WrongScope));
    assert(result == Classification::NotAssessed(NotAssessedReason::WrongScope));
}

fn witness_overlay_leaves_non_findings_alone() {
    let result = overlay(Classification::Retained, Some(NotAssessedReason::OwnerExempt));
    assert(result == Classification::Retained);
}

fn main() {
}

}
