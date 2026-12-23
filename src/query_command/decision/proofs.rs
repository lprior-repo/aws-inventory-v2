//! Kani harnesses for the model invariants the pure kernels own
//! (`specs/tla/query_library/README.md`, *Invariants*). They use only the
//! dependency-free `decision` module, so they run in
//! `verification/query-library-kani`.

use super::*;

const KEYS: usize = 4;

fn outcomes() -> [KeyOutcome; KEYS] {
    kani::any()
}

fn folded(outcomes: &[KeyOutcome]) -> ScopeFold {
    let mut fold = ScopeFold::default();
    for outcome in outcomes {
        fold = fold.add(*outcome);
    }
    fold
}

/// `CoverageHonest` / `NeverAnswerIncomplete` for one (account, region): a
/// missing planned key is MissingScope, and Complete only when no key is
/// missing and every stored key is Complete.
#[kani::proof]
#[kani::unwind(6)]
fn scope_fold_is_complete_only_if_every_key_is() {
    let outcomes = outcomes();
    let count: usize = kani::any();
    kani::assume(count <= KEYS);
    let keys = &outcomes[..count];
    let missing: bool = kani::any();
    let fold = folded(keys).finish(missing);
    if missing {
        assert!(fold == Fold::MissingScope);
    }
    assert!(
        (fold == Fold::Complete)
            == (!missing && keys.iter().all(|outcome| *outcome == KeyOutcome::Complete))
    );
    if !missing && keys.iter().any(|outcome| *outcome == KeyOutcome::Partial) {
        assert!(fold == Fold::Partial);
    }
}

/// Row order never changes the fold: `add` commutes and is idempotent.
#[kani::proof]
fn scope_fold_is_order_independent() {
    let start: ScopeFold = kani::any();
    let (left, right): (KeyOutcome, KeyOutcome) = (kani::any(), kani::any());
    assert!(start.add(left).add(right) == start.add(right).add(left));
    assert!(start.add(left).add(left) == start.add(left));
}

/// The coverage gate: nothing observed is `not_swept`, anything not
/// Complete is `coverage_incomplete`, and only all-Complete passes.
#[kani::proof]
fn coverage_gate_admits_only_observed_complete_selections() {
    let observed: usize = kani::any();
    let all_complete: bool = kani::any();
    match early_gate(observed, all_complete) {
        None => {
            assert!(observed > 0 && all_complete);
        }
        Some(Reason::NotSwept) => {
            assert!(observed == 0);
        }
        Some(Reason::CoverageIncomplete) => {
            assert!(observed > 0 && !all_complete);
        }
        Some(_) => {
            panic!("the gate names only its two reasons");
        }
    }
}

/// `NoTruncation`: a scan step either stays within both caps, counting the
/// row and charging its bytes exactly, or refuses; rows are checked first.
#[kani::proof]
fn scan_bounds_refuse_and_never_pass_a_cap() {
    let (rows, bytes, charge, max_rows, max_bytes): (usize, usize, usize, usize, usize) = (
        kani::any(),
        kani::any(),
        kani::any(),
        kani::any(),
        kani::any(),
    );
    match scan_step(rows, bytes, charge, max_rows, max_bytes) {
        Ok((next_rows, next_bytes)) => {
            assert!(next_rows == rows + 1 && next_rows <= max_rows);
            assert!(next_bytes == bytes + charge && next_bytes <= max_bytes);
        }
        Err(Reason::TooManyRows) => {
            assert!(rows >= max_rows);
        }
        Err(Reason::TooLarge) => {
            assert!(rows < max_rows);
            assert!(
                bytes
                    .checked_add(charge)
                    .is_none_or(|total| total > max_bytes)
            );
        }
        Err(_) => {
            panic!("a scan step names only rows or bytes");
        }
    }
    let (count, limit): (usize, usize) = (kani::any(), kani::any());
    assert!(over(count, limit) == (count > limit));
    assert!((capture_limit(count, limit) == Reason::TooManyScopes) == (count > limit));
    let elapsed: bool = kani::any();
    assert!((truncation(elapsed) == Reason::Timeout) == elapsed);
}

/// `SelectionExact`: a found position holds exactly the wanted id, and an
/// id that is absent is never resolved to a neighbour.
#[kani::proof]
#[kani::unwind(6)]
fn selection_is_exact() {
    let ids: [u32; KEYS] = kani::any();
    let wanted: u32 = kani::any();
    match position_of(&ids, wanted) {
        Some(position) => {
            assert!(ids[position] == wanted);
            assert!(ids[..position].iter().all(|id| *id != wanted));
        }
        None => {
            assert!(ids.iter().all(|id| *id != wanted));
        }
    }
}

/// Library ids are exactly `pack * 10 + ordinal` for packs 1..=20 and
/// ordinals 1..=5, so `Q1`, `Q2` and every other id are never library ids.
#[kani::proof]
fn library_ids_round_trip() {
    let id: u32 = kani::any();
    match library_coordinates(id) {
        Some((pack, ordinal)) => {
            assert!((1..=20).contains(&pack) && (1..=5).contains(&ordinal));
            assert!(u32::from(pack) * 10 + u32::from(ordinal) == id);
        }
        None => {
            let pack = id / 10;
            let ordinal = id % 10;
            assert!(!((1..=20).contains(&pack) && (1..=5).contains(&ordinal)));
        }
    }
}
