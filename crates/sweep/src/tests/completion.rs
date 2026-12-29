#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use crate::{ScopeOutcome, ScopeOutcomes};

#[test]
fn every_incomplete_scope_outcome_prevents_collection_success() {
    for outcome in [
        ScopeOutcome::Partial,
        ScopeOutcome::Inaccessible,
        ScopeOutcome::Unsupported,
        ScopeOutcome::Failed,
        ScopeOutcome::Unobserved,
    ] {
        let mut outcomes = ScopeOutcomes::default();
        outcomes.record(outcome);
        assert_eq!(outcomes.incomplete_count(), Some(1), "{outcome:?}");
        assert!(!outcomes.is_collection_complete(0), "{outcome:?}");
    }
}

#[test]
fn completed_scopes_require_no_remaining_work() {
    let outcomes = ScopeOutcomes {
        complete: u64::MAX,
        ..ScopeOutcomes::default()
    };
    assert_eq!(outcomes.incomplete_count(), Some(0));
    assert!(outcomes.is_collection_complete(0));
    assert!(!outcomes.is_collection_complete(1));
    assert!(ScopeOutcomes::default().is_collection_complete(0));
}

#[test]
fn overflowing_incomplete_counts_cannot_be_reported_as_complete() {
    let outcomes = ScopeOutcomes {
        partial: u64::MAX,
        ..ScopeOutcomes::default()
    };
    assert_eq!(outcomes.incomplete_count(), Some(u64::MAX));
    let overflow = ScopeOutcomes {
        unobserved: 1,
        ..outcomes
    };
    assert_eq!(overflow.incomplete_count(), None);
    assert!(!overflow.is_collection_complete(0));
}
