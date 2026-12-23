//! Kani harnesses for the model invariants the pure planner owns
//! (`specs/tla/snapshot_writer/README.md`, *Invariants*). They use only the
//! dependency-free `decision` module, so they run in
//! `verification/snapshot-writer-kani` as well as in this crate.

use super::decision::*;

/// Stands for `ScopeOutcome`; `COMPLETE` and `MIXED` (Partial) are two of them.
const COMPLETE: u8 = 0;
const MIXED: u8 = 1;

fn any_outcome() -> u8 {
    let outcome: u8 = kani::any();
    kani::assume(outcome < 6);
    outcome
}

/// `CatalogMatches`, `TimesBounded` and the bounds refusal: nothing passes
/// `Refusal` unless every check holds, and the first failing check names it.
#[kani::proof]
fn refusal_admits_only_bounded_consistent_reads() {
    let checks: Checks = kani::any();
    match first_refusal(checks) {
        None => {
            assert!(checks.catalog_matches);
            assert!(0 <= checks.started_ms && checks.started_ms <= checks.finished_ms);
            assert!(!checks.over_bounds);
            assert!(
                checks
                    .latest_stored_ms
                    .is_none_or(|stored| stored <= checks.finished_ms)
            );
        }
        Some(Refusal::Catalog) => assert!(!checks.catalog_matches),
        Some(Refusal::Clock) => {
            assert!(checks.catalog_matches);
            assert!(checks.started_ms < 0 || checks.started_ms > checks.finished_ms);
        }
        Some(Refusal::Bounds) => {
            assert!(checks.catalog_matches && checks.over_bounds);
            assert!(0 <= checks.started_ms && checks.started_ms <= checks.finished_ms);
        }
        Some(Refusal::Future) => {
            assert!(checks.catalog_matches && !checks.over_bounds);
            assert!(
                checks
                    .latest_stored_ms
                    .is_some_and(|stored| stored > checks.finished_ms)
            );
        }
        Some(_) => assert!(false),
    }
}

/// Coverage folding: Complete only if every key is; the fold is commutative
/// and associative, so PostgreSQL's row order cannot change the file.
#[kani::proof]
fn coverage_fold_is_honest_and_order_independent() {
    let (a, b, c) = (any_outcome(), any_outcome(), any_outcome());
    let f = |left, right| fold(left, right, MIXED);
    assert_eq!(f(a, b) == COMPLETE, a == COMPLETE && b == COMPLETE);
    assert_eq!(f(a, b), f(b, a));
    assert_eq!(f(f(a, b), c), f(a, f(b, c)));
    assert_eq!(f(a, a), a);
}

/// `CandidateTagsAdmitted`: a scope's tags (and `SweepCompletion::Complete`)
/// need every expected entry, all Complete.
#[kani::proof]
fn tag_admission_needs_the_full_complete_product() {
    let found: usize = kani::any();
    let complete: bool = kani::any();
    let product: Option<usize> = kani::any();
    if scope_admitted(found, complete, product) {
        assert!(complete && found > 0 && product == Some(found));
    }
    assert!(!scope_admitted(found, false, product));
    assert!(!scope_admitted(found, complete, None));
}

/// `SealTerminates` and `SealStable` against an adversarial encoder: at most
/// `MAX_SEAL_ITERATIONS` encodings, and an accepted length encodes to itself.
#[kani::proof]
#[kani::unwind(18)]
fn seal_terminates_and_accepts_only_a_fixed_point() {
    let mut calls = 0_usize;
    let mut last = None;
    let start: u64 = kani::any();
    let result = fixed_point(start, MAX_SEAL_ITERATIONS, |guess| {
        calls = calls.saturating_add(1);
        let encoded: u64 = kani::any();
        last = Some((guess, encoded));
        Ok::<_, ()>(encoded)
    });
    assert!(calls <= MAX_SEAL_ITERATIONS);
    match result {
        Ok(Some(length)) => assert_eq!(last, Some((length, length))),
        Ok(None) => assert_eq!(calls, MAX_SEAL_ITERATIONS),
        Err(()) => assert!(false),
    }
}

/// The model's monotone encoder (CBOR integer widths grow with offsets) on
/// small inputs: starting above the directory, the loop always settles.
#[kani::proof]
#[kani::unwind(18)]
fn seal_settles_for_monotone_widths() {
    let payload: u64 = kani::any();
    kani::assume(payload < 1 << 20);
    let width = |value: u64| -> u64 {
        if value < 24 {
            1
        } else if value < 1 << 8 {
            2
        } else if value < 1 << 16 {
            3
        } else {
            5
        }
    };
    let encode = |guess: u64| {
        Ok::<_, ()>(
            40_u64
                .saturating_add(width(guess))
                .saturating_add(width(guess.saturating_add(payload))),
        )
    };
    let result = fixed_point(SEAL_START, MAX_SEAL_ITERATIONS, encode);
    assert!(matches!(result, Ok(Some(_))));
    if let Ok(Some(length)) = result {
        assert_eq!(encode(length), Ok(length));
    }
}

/// `UnchangedMatchesLatest`, `NoRedundantPublish`, `AppendOnly`, `FileCount`,
/// `DirBudget` and `DirectoryReadable` as admission decides them.
#[kani::proof]
fn admission_keeps_history_append_only_and_bounded() {
    let listing: Option<Listing> = kani::any();
    let restates: bool = kani::any();
    let finished: i64 = kani::any();
    let length: u64 = kani::any();
    let limits: Limits = kani::any();
    match admission(listing, restates, finished, length, limits) {
        Decision::Unchanged => {
            assert!(
                restates && listing.is_some_and(|listing| listing.latest_finished_ms.is_some())
            );
        }
        Decision::Publish => {
            let Some(listing) = listing else {
                assert!(false);
                return;
            };
            assert!(!restates || listing.latest_finished_ms.is_none());
            assert!(
                listing
                    .latest_finished_ms
                    .is_none_or(|latest| latest < finished)
            );
            assert!(listing.files < limits.files);
            assert!(
                listing
                    .bytes
                    .checked_add(length)
                    .is_some_and(|bytes| bytes <= limits.bytes)
            );
        }
        Decision::Refuse(Refusal::HistoryInvalid) => assert!(listing.is_none()),
        Decision::Refuse(Refusal::Stale) => {
            assert!(
                !restates || listing.is_some_and(|listing| listing.latest_finished_ms.is_none())
            );
            assert!(listing.is_some_and(|listing| {
                listing
                    .latest_finished_ms
                    .is_some_and(|latest| latest >= finished)
            }));
        }
        Decision::Refuse(Refusal::Count) => {
            assert!(listing.is_some_and(|listing| listing.files >= limits.files));
        }
        Decision::Refuse(Refusal::Budget) => {
            assert!(listing.is_some_and(|listing| {
                listing
                    .bytes
                    .checked_add(length)
                    .is_none_or(|bytes| bytes > limits.bytes)
            }));
        }
        Decision::Refuse(_) => assert!(false),
    }
}
