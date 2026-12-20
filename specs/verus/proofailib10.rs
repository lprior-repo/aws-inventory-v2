#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod production_query_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

/// Compose the production kind comparison, selected-scope predicate, fold
/// transition and final admission predicate over the captured EKS fixture.
/// The extra ECS scope is ignored; missing EKS coverage rejects admission.
fn composed_eks_fixture_admission_and_missing_coverage() {
    let eks_kind = [
        97u8,
        119,
        115,
        58,
        58,
        101,
        107,
        115,
        58,
        58,
        99,
        108,
        117,
        115,
        116,
        101,
        114,
    ];
    let ecs_kind = [97u8, 119, 115, 58, 58, 101, 99, 115, 58, 58, 99, 108, 117, 115, 116, 101, 114];
    let account_a = [49u8, 49, 49, 49, 49, 49, 49, 49, 49, 49, 49, 49];
    let account_b = [50u8, 50, 50, 50, 50, 50, 50, 50, 50, 50, 50, 50];
    let east = [117u8, 115, 45, 101, 97, 115, 116, 45, 49];
    let west = [117u8, 115, 45, 119, 101, 115, 116, 45, 50];

    let eks_a_match = production_query_core::native_kind_equality(
        eks_kind.as_slice(),
        eks_kind.as_slice(),
    );
    let eks_b_match = production_query_core::native_kind_equality(
        eks_kind.as_slice(),
        eks_kind.as_slice(),
    );
    let ecs_match = production_query_core::native_kind_equality(
        ecs_kind.as_slice(),
        eks_kind.as_slice(),
    );
    assert(eks_a_match);
    assert(eks_b_match);
    assert(!ecs_match);
    let a_account_match = production_query_core::native_kind_equality(
        account_a.as_slice(),
        account_a.as_slice(),
    );
    let b_account_match = production_query_core::native_kind_equality(
        account_b.as_slice(),
        account_b.as_slice(),
    );
    let east_region_match = production_query_core::native_kind_equality(
        east.as_slice(),
        east.as_slice(),
    );
    let west_region_match = production_query_core::native_kind_equality(
        west.as_slice(),
        west.as_slice(),
    );
    let accounts_are_distinct = !production_query_core::native_kind_equality(
        account_a.as_slice(),
        account_b.as_slice(),
    );
    let regions_are_distinct = !production_query_core::native_kind_equality(
        east.as_slice(),
        west.as_slice(),
    );
    assert(a_account_match);
    assert(b_account_match);
    assert(east_region_match);
    assert(west_region_match);
    assert(accounts_are_distinct);
    assert(regions_are_distinct);

    let scope_a_matches = production_query_core::coverage_scope_matches(
        eks_a_match,
        a_account_match,
        east_region_match,
    );
    assert(scope_a_matches);
    let scope_a = production_query_core::coverage_scope_step(false, true, scope_a_matches, true);
    let scope_b_matches = production_query_core::coverage_scope_matches(
        eks_b_match,
        b_account_match,
        west_region_match,
    );
    assert(scope_b_matches);
    let scope_b = production_query_core::coverage_scope_step(
        scope_a.0,
        scope_a.1,
        scope_b_matches,
        true,
    );
    let ecs_scope_matches = production_query_core::coverage_scope_matches(ecs_match, true, true);
    assert(!ecs_scope_matches);
    let complete_with_ecs_sibling = production_query_core::coverage_scope_step(
        scope_b.0,
        scope_b.1,
        ecs_scope_matches,
        true,
    );
    let complete_fixture_admitted = production_query_core::coverage_scope_result(
        complete_with_ecs_sibling.0,
        complete_with_ecs_sibling.1,
    );
    assert(complete_fixture_admitted);

    let missing_a_matches = production_query_core::coverage_scope_matches(
        eks_a_match,
        a_account_match,
        east_region_match,
    );
    let missing_a = production_query_core::coverage_scope_step(
        false,
        true,
        missing_a_matches,
        false,
    );
    let after_b = production_query_core::coverage_scope_step(
        missing_a.0,
        missing_a.1,
        scope_b_matches,
        true,
    );
    let after_ecs = production_query_core::coverage_scope_step(
        after_b.0,
        after_b.1,
        ecs_scope_matches,
        true,
    );
    let missing_fixture_admitted = production_query_core::coverage_scope_result(
        after_ecs.0,
        after_ecs.1,
    );
    assert(!missing_fixture_admitted);

    // A B-only filter excludes the missing A scope and admits B, without using
    // the ECS sibling as a substitute for EKS coverage.
    let a_excluded_by_filter = production_query_core::coverage_scope_matches(
        eks_a_match,
        false,
        false,
    );
    let filtered_a = production_query_core::coverage_scope_step(
        false,
        true,
        a_excluded_by_filter,
        false,
    );
    let filtered_b = production_query_core::coverage_scope_step(
        filtered_a.0,
        filtered_a.1,
        scope_b_matches,
        true,
    );
    let filtered_ecs = production_query_core::coverage_scope_step(
        filtered_b.0,
        filtered_b.1,
        ecs_scope_matches,
        true,
    );
    let b_only_admitted = production_query_core::coverage_scope_result(
        filtered_ecs.0,
        filtered_ecs.1,
    );
    assert(b_only_admitted);
}

/// The production coverage fold cannot admit an empty selection as a zero.
fn empty_cluster_scope_is_not_admitted() {
    let no_scope = production_query_core::coverage_scope_step(false, true, false, true);
    let admitted = production_query_core::coverage_scope_result(no_scope.0, no_scope.1);
    assert(!admitted);
}

/// Identity repeats and detail evidence use the production projection gates.
fn cluster_identity_and_detail_gates_are_required() {
    let new_identity = production_query_core::identity_repeat_is_consistent(false, false);
    let matching_repeat = production_query_core::identity_repeat_is_consistent(true, true);
    let conflicting_repeat = production_query_core::identity_repeat_is_consistent(true, false);
    assert(new_identity);
    assert(matching_repeat);
    assert(!conflicting_repeat);

    let complete_details = production_query_core::projection_is_safe(true, true, true, true, true);
    let missing_details = production_query_core::projection_is_safe(true, true, true, true, false);
    let missing_coverage = production_query_core::projection_is_safe(true, true, false, true, true);
    assert(complete_details);
    assert(!missing_details);
    assert(!missing_coverage);
}

fn main() {
}

} // verus!
