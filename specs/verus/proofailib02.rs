#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

// ailib02 volumes query pack: proof harness over the real production decision
// core (crates/assessment/src/query/library/decision_core.rs), linked with
// #[path]. decision_core holds the pure admission gates the production fold in
// decision::coverage_complete_by_scopes applies to every coverage scope:
// coverage_scope_matches, coverage_scope_step and coverage_scope_result are the
// single admission gate used by InventoryPack::run (library.rs) before any SQL
// executes. Exact per-question rows for the two-account fixture are asserted in
// crates/assessment/tests/ailib02.rs against the bound SQL in
// library.rs::sql_for; this harness proves the admission decision itself on the
// two-account captured fixture: one Partial scope rejects unfiltered and
// B-filtered runs, an exact-match A-filtered run admits, kind and account
// mismatches never cross-match, and conflicting identity repeats reject while
// identical repeats deduplicate.

#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod production_decision_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

// Two-account captured fixture, volumes subject. Each coverage scope is a
// triple of match booleans fed to the production core in the order the
// production fold visits scopes: A-east first (fold order AB).
//   A volumes: subject match yes; matches filter only when unfiltered.
//   B volumes: subject match yes; matches filter "B" or unfiltered.
//   C instances: subject match never (kind exclusion).
const A_VOLUMES_UNFILTERED: (bool, bool, bool) = (true, true, true);

const A_VOLUMES_B_FILTER: (bool, bool, bool) = (true, false, true);

const B_VOLUMES_UNFILTERED: (bool, bool, bool) = (true, true, true);

const B_VOLUMES_B_FILTER: (bool, bool, bool) = (true, true, true);

const C_INSTANCES_B_FILTER: (bool, bool, bool) = (false, true, true);

// One production fold step over a scope; status Complete iff scope_complete.
fn fold_step(
    matched: bool,
    complete_all: bool,
    scope: (bool, bool, bool),
    scope_complete: bool,
) -> (result: (bool, bool))
    ensures
        result.0 == (matched || scope.0 && scope.1 && scope.2),
        result.1 == (complete_all && (!(scope.0 && scope.1 && scope.2) || scope_complete)),
{
    let scope_matches = production_decision_core::coverage_scope_matches(scope.0, scope.1, scope.2);
    production_decision_core::coverage_scope_step(
        matched,
        complete_all,
        scope_matches,
        scope_complete,
    )
}

fn fold_two_scopes(
    first: (bool, bool, bool),
    first_complete: bool,
    second: (bool, bool, bool),
    second_complete: bool,
) -> (admitted: bool)
    ensures
        admitted == ((first.0 && first.1 && first.2 || second.0 && second.1 && second.2) && (!(
        first.0 && first.1 && first.2) || first_complete) && (!(second.0 && second.1 && second.2)
            || second_complete)),
{
    let first_matches = first.0 && first.1 && first.2;
    let second_matches = second.0 && second.1 && second.2;
    let after_first = fold_step(false, true, first, first_complete);
    let after_second = fold_step(after_first.0, after_first.1, second, second_complete);
    assert(after_first.0 == first_matches);
    assert(after_first.1 == (!first_matches || first_complete));
    assert(after_second.0 == (first_matches || second_matches));
    assert(after_second.1 == ((!first_matches || first_complete) && (!second_matches
        || second_complete)));
    production_decision_core::coverage_scope_result(after_second.0, after_second.1)
}

// Success witness: both volumes scopes complete => unfiltered admission is
// true, so InventoryPack::run proceeds to the bound SQL that
// tests/ailib02.rs checks against the exact expected rows for all five
// questions.
pub fn complete_scopes_admit_unfiltered() -> (admitted: bool)
    ensures
        admitted == true,
{
    fold_two_scopes(A_VOLUMES_UNFILTERED, true, B_VOLUMES_UNFILTERED, true)
}

// Adverse witness: coverage removed from the B scope (A east complete, B
// west partial) rejects unfiltered runs (no invented zero)...
pub fn partial_scope_rejects_unfiltered() -> (admitted: bool)
    ensures
        admitted == false,
{
    fold_two_scopes(A_VOLUMES_UNFILTERED, true, B_VOLUMES_UNFILTERED, false)
}

// ...and B-filtered runs (no cross-account match into the partial scope).
pub fn partial_scope_rejects_b_filter() -> (admitted: bool)
    ensures
        admitted == false,
{
    fold_two_scopes(A_VOLUMES_B_FILTER, true, B_VOLUMES_B_FILTER, false)
}

// The exact A-filtered run still admits on the partial fixture.
pub fn partial_scope_admits_exact_a_filter() -> (admitted: bool)
    ensures
        admitted == true,
{
    fold_two_scopes(A_VOLUMES_UNFILTERED, true, A_VOLUMES_B_FILTER, false)
}

// The admission bridge used by library.rs::coverage_admitted equals the
// report-level decision on every bool combination of the fixture fold.
pub fn coverage_admitted_matches_report_decision(
    has_matching_scope: bool,
    all_matching_complete: bool,
) -> (bridged: bool)
    ensures
        bridged == (has_matching_scope && all_matching_complete),
{
    let report = production_decision_core::coverage_scope_result(
        has_matching_scope,
        all_matching_complete,
    );
    assert(report == (has_matching_scope && all_matching_complete));
    report
}

// Exhaustive semantics of the pure gates over the full bool domain.
pub fn coverage_result_is_exact_conjunction(has: bool, all: bool) -> (exact: bool)
    ensures
        exact == true,
{
    let gate = production_decision_core::coverage_result_is_complete(has, all);
    gate == (has && all)
}

pub fn scope_matches_is_exact_conjunction(
    subject_match: bool,
    account_match: bool,
    region_match: bool,
) -> (exact: bool)
    ensures
        exact == true,
{
    let gate = production_decision_core::coverage_scope_matches(
        subject_match,
        account_match,
        region_match,
    );
    gate == (subject_match && account_match && region_match)
}

pub fn scope_step_is_exact(has: bool, all: bool, matches: bool, complete: bool) -> (exact: bool)
    ensures
        exact == true,
{
    let gate = production_decision_core::coverage_scope_step(has, all, matches, complete);
    gate.0 == (has || matches) && gate.1 == (all && (!matches || complete))
}

// Kind exclusion: only exact native-kind equality matches the volumes
// subject; an instance row can never cross into the volumes pack.
pub fn kind_volumes_exact_match() -> (matches: bool)
    ensures
        matches == true,
{
    let volumes: &[u8] = &[65u8, 87, 83, 58, 58, 69, 67, 50, 58, 58, 86, 111, 108, 117, 109, 101];
    let instance: &[u8] = &[
        65u8,
        87,
        83,
        58,
        58,
        69,
        67,
        50,
        58,
        58,
        73,
        110,
        115,
        116,
        97,
        110,
        99,
        101,
    ];
    let same = production_decision_core::native_kind_equality(volumes, volumes);
    let distinct = production_decision_core::native_kind_equality(volumes, instance);
    same && !distinct
}

pub fn kind_and_account_exclusion_are_exact(
    subject_match: bool,
    account_match: bool,
    region_match: bool,
) -> (matches: bool)
    ensures
        matches == (subject_match && account_match && region_match),
{
    production_decision_core::coverage_scope_matches(subject_match, account_match, region_match)
}

// Boundary witness: repeating one identity with an identical payload is
// consistent (dedup allowed, no duplicated aggregate); a conflicting
// payload repeat rejects before publication.
pub fn identity_repeat_boundaries() -> (checked: bool)
    ensures
        checked == true,
{
    let fresh = production_decision_core::classify_identity_repeat(false, false);
    let fresh_matching = production_decision_core::classify_identity_repeat(false, true);
    let repeated_matching = production_decision_core::classify_identity_repeat(true, true);
    let repeated_conflicting = production_decision_core::classify_identity_repeat(true, false);
    assert(fresh == production_decision_core::IdentityRepeat::New);
    assert(fresh_matching == production_decision_core::IdentityRepeat::New);
    assert(repeated_matching == production_decision_core::IdentityRepeat::Duplicate);
    assert(repeated_conflicting == production_decision_core::IdentityRepeat::Conflict);
    let fresh_is_new = match fresh {
        production_decision_core::IdentityRepeat::New => true,
        production_decision_core::IdentityRepeat::Duplicate => false,
        production_decision_core::IdentityRepeat::Conflict => false,
    };
    let fresh_matching_is_new = match fresh_matching {
        production_decision_core::IdentityRepeat::New => true,
        production_decision_core::IdentityRepeat::Duplicate => false,
        production_decision_core::IdentityRepeat::Conflict => false,
    };
    let repeated_matching_is_duplicate = match repeated_matching {
        production_decision_core::IdentityRepeat::New => false,
        production_decision_core::IdentityRepeat::Duplicate => true,
        production_decision_core::IdentityRepeat::Conflict => false,
    };
    let repeated_conflicting_is_conflict = match repeated_conflicting {
        production_decision_core::IdentityRepeat::New => false,
        production_decision_core::IdentityRepeat::Duplicate => false,
        production_decision_core::IdentityRepeat::Conflict => true,
    };
    fresh_is_new
        && fresh_matching_is_new
        && repeated_matching_is_duplicate
        && repeated_conflicting_is_conflict
}

pub fn identity_repeat_is_exact(same_identity: bool, same_payload: bool) -> (exact: bool)
    ensures
        exact == true,
{
    let classification = production_decision_core::classify_identity_repeat(
        same_identity,
        same_payload,
    );
    if !same_identity {
        assert(classification == production_decision_core::IdentityRepeat::New);
        match classification {
            production_decision_core::IdentityRepeat::New => true,
            production_decision_core::IdentityRepeat::Duplicate => false,
            production_decision_core::IdentityRepeat::Conflict => false,
        }
    } else if same_payload {
        assert(classification == production_decision_core::IdentityRepeat::Duplicate);
        match classification {
            production_decision_core::IdentityRepeat::New => false,
            production_decision_core::IdentityRepeat::Duplicate => true,
            production_decision_core::IdentityRepeat::Conflict => false,
        }
    } else {
        assert(classification == production_decision_core::IdentityRepeat::Conflict);
        match classification {
            production_decision_core::IdentityRepeat::New => false,
            production_decision_core::IdentityRepeat::Duplicate => false,
            production_decision_core::IdentityRepeat::Conflict => true,
        }
    }
}

pub fn projection_safety_is_exact_conjunction(
    subject_match: bool,
    contract_valid: bool,
    coverage_complete: bool,
    identity_consistent: bool,
    detail_supported: bool,
) -> (exact: bool)
    ensures
        exact == true,
{
    let gate = production_decision_core::projection_is_safe(
        subject_match,
        contract_valid,
        coverage_complete,
        identity_consistent,
        detail_supported,
    );
    gate == (subject_match && contract_valid && coverage_complete && identity_consistent
        && detail_supported)
}

// Cross-account exclusion with a mixed-kind report: filtering to account B
// admits only the B volumes scope; the complete A volumes scope and the
// complete C instances scope never match the exact account/kind filter.
pub fn account_filter_b_admits_only_b_volumes() -> (admitted: bool)
    ensures
        admitted == true,
{
    let after_a = fold_step(false, true, A_VOLUMES_B_FILTER, true);
    let after_b = fold_step(after_a.0, after_a.1, B_VOLUMES_B_FILTER, true);
    let after_c = fold_step(after_b.0, after_b.1, C_INSTANCES_B_FILTER, true);
    production_decision_core::coverage_scope_result(after_c.0, after_c.1)
}

// The nonmatching scopes cannot rescue a partially covered selection:
// skipping them leaves the aggregate unchanged.
pub fn nonmatching_scope_does_not_change_admission(has: bool, all: bool, complete: bool) -> (same:
    bool)
    ensures
        same == true,
{
    let with = production_decision_core::coverage_scope_step(has, all, false, complete);
    with.0 == has && with.1 == all
}

// Fold-order determinism: the same two scopes in reversed order produce
// the identical admission decision (conjunction aggregates are
// order-invariant).
pub fn fold_order_does_not_change_admission() -> (same: bool)
    ensures
        same == true,
{
    let forward = fold_two_scopes(A_VOLUMES_UNFILTERED, true, B_VOLUMES_UNFILTERED, false);
    let reversed = fold_two_scopes(B_VOLUMES_UNFILTERED, false, A_VOLUMES_UNFILTERED, true);
    forward == reversed
}

fn main() {
}

} // verus!
