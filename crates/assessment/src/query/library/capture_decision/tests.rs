#![allow(
    clippy::panic_in_result_fn,
    reason = "test assertions in fallible tests, as in the other command tests"
)]

use super::*;
use proptest::prelude::*;

const OUTCOMES: [KeyOutcome; 3] = [KeyOutcome::Complete, KeyOutcome::Partial, KeyOutcome::Other];

#[test]
fn every_reason_has_its_model_name() {
    let names = [
        (Reason::UnknownId, "unknown_id"),
        (Reason::UnknownName, "unknown_name"),
        (Reason::InvalidId, "invalid_id"),
        (Reason::DatabaseRequired, "database_required"),
        (Reason::InvalidFilter, "invalid_filter"),
        (Reason::UnsupportedSchema, "unsupported_schema"),
        (Reason::DbUnavailable, "db_unavailable"),
        (Reason::CatalogMismatch, "catalog_mismatch"),
        (Reason::TooManyScopes, "too_many_scopes"),
        (Reason::NotSwept, "not_swept"),
        (Reason::CoverageIncomplete, "coverage_incomplete"),
        (Reason::SnapshotExpired, "snapshot_expired"),
        (Reason::TooManyRows, "too_many_rows"),
        (Reason::TooLarge, "too_large"),
        (Reason::Timeout, "timeout"),
        (Reason::ResultTooLarge, "result_too_large"),
        (Reason::Rejected, "rejected"),
        (Reason::Unavailable, "unavailable"),
        (Reason::Cancelled, "cancelled"),
        (Reason::InvalidStoredData, "invalid_stored_data"),
    ];
    for (reason, name) in names {
        assert_eq!(reason.as_str(), name);
        assert_eq!(reason.to_string(), name);
    }
}

#[test]
fn library_coordinates_cover_exactly_q11_to_q205() {
    assert_eq!(library_coordinates(11), Some((1, 1)));
    assert_eq!(library_coordinates(205), Some((20, 5)));
    assert_eq!(library_coordinates(143), Some((14, 3)));
    for outside in [0, 1, 2, 9, 10, 16, 20, 206, 210, 211, 1_011, u32::MAX] {
        assert_eq!(library_coordinates(outside), None, "{outside}");
    }
}

#[test]
fn position_of_finds_only_the_exact_id() {
    let ids = [1, 2, 11, 12];
    assert_eq!(position_of(&ids, 11), Some(2));
    assert_eq!(position_of(&ids, 13), None);
    assert_eq!(position_of(&[], 1), None);
}

#[test]
fn fold_names_missing_keys_first_then_partial_then_failed() {
    let partial = ScopeFold::default()
        .add(KeyOutcome::Partial)
        .add(KeyOutcome::Other);
    assert_eq!(partial.finish(true), Fold::MissingScope);
    assert_eq!(partial.finish(false), Fold::Partial);
    assert_eq!(
        ScopeFold::default().add(KeyOutcome::Other).finish(false),
        Fold::Failed
    );
    assert_eq!(
        ScopeFold::default().add(KeyOutcome::Complete).finish(false),
        Fold::Complete
    );
    assert_eq!(ScopeFold::default().finish(false), Fold::Complete);
}

#[test]
fn early_gate_and_bounds_refuse_one_past_the_limit() {
    assert_eq!(early_gate(0, true), Some(Reason::NotSwept));
    assert_eq!(early_gate(0, false), Some(Reason::NotSwept));
    assert_eq!(early_gate(1, false), Some(Reason::CoverageIncomplete));
    assert_eq!(early_gate(1, true), None);
    assert!(!over(4, 4) && over(5, 4));
    assert_eq!(scan_step(3, 10, 5, 4, 15), Ok((4, 15)));
    assert_eq!(scan_step(4, 10, 5, 4, 15), Err(Reason::TooManyRows));
    assert_eq!(scan_step(3, 10, 6, 4, 15), Err(Reason::TooLarge));
    assert_eq!(
        scan_step(usize::MAX, 0, 0, usize::MAX, 1),
        Err(Reason::TooManyRows)
    );
    assert_eq!(
        scan_step(0, usize::MAX, 1, 4, usize::MAX),
        Err(Reason::TooLarge)
    );
    assert_eq!(capture_limit(5, 4), Reason::TooManyScopes);
    assert_eq!(capture_limit(4, 4), Reason::TooLarge);
    assert_eq!(truncation(true), Reason::Timeout);
    assert_eq!(truncation(false), Reason::ResultTooLarge);
}

proptest! {
    #[test]
    fn fold_is_complete_only_when_every_key_is_and_none_is_missing(
        picks in proptest::collection::vec(0_usize..3, 0..12),
        missing in any::<bool>(),
        rotate in 0_usize..12,
    ) {
        let outcomes = picks.iter().filter_map(|pick| OUTCOMES.get(*pick).copied()).collect::<Vec<_>>();
        let fold = outcomes.iter().fold(ScopeFold::default(), |fold, outcome| fold.add(*outcome));
        let mut other = outcomes.clone();
        if !other.is_empty() {
            let length = other.len();
            other.rotate_left(rotate.checked_rem(length).unwrap_or(0));
            other.reverse();
        }
        let reordered = other.iter().fold(ScopeFold::default(), |fold_iter, outcome| fold_iter.add(*outcome));
        prop_assert_eq!(fold, reordered);
        let complete = fold.finish(missing) == Fold::Complete;
        prop_assert_eq!(complete, !missing && outcomes.iter().all(|outcome| *outcome == KeyOutcome::Complete));
    }

    #[test]
    fn a_scan_never_passes_a_bound(charges in proptest::collection::vec(0_usize..10, 0..20), max_rows in 0_usize..12, max_bytes in 0_usize..60) {
        let mut state = Ok((0, 0));
        let mut seen: usize = 0;
        for charge in &charges {
            let Ok((rows, bytes)) = state else { break };
            state = scan_step(rows, bytes, *charge, max_rows, max_bytes);
            seen = seen.saturating_add(1);
            if let Ok((resolved_rows, resolved_bytes)) = state {
                prop_assert!(resolved_rows <= max_rows && resolved_bytes <= max_bytes);
                prop_assert_eq!(resolved_rows, seen);
            }
        }
        let total = charges.iter().take(seen).sum::<usize>();
        if state.is_ok() {
            prop_assert_eq!(state, Ok((charges.len(), total)));
        }
    }
}
