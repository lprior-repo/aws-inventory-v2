#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod production_query_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

fn fixture_row_is_safe(
    kind_matches: bool,
    account_region_match: bool,
    covered: bool,
    detail_supported: bool,
) -> (result: bool)
    ensures
        result == (kind_matches && account_region_match && covered && detail_supported),
{
    let matching_scope = production_query_core::coverage_scope_matches(kind_matches, true, true);
    let scope_matches = matching_scope && account_region_match;
    let (_, all_complete) = production_query_core::coverage_scope_step(
        false,
        true,
        scope_matches,
        covered,
    );
    let coverage_complete = production_query_core::coverage_scope_result(
        scope_matches,
        all_complete,
    );
    production_query_core::projection_is_safe(
        kind_matches,
        true,
        coverage_complete,
        true,
        detail_supported,
    )
}

fn two_account_log_group_coverage_is_admitted_only_when_both_scopes_are_complete() {
    let expected_kind = [
        65u8,
        87,
        83,
        58,
        58,
        76,
        111,
        103,
        115,
        58,
        58,
        76,
        111,
        103,
        71,
        114,
        111,
        117,
        112,
    ];
    let account_a_id = [49u8, 49, 49, 49, 49, 49, 49, 49, 49, 49, 49, 49];
    let account_b_id = [50u8, 50, 50, 50, 50, 50, 50, 50, 50, 50, 50, 50];
    let east_id = [117u8, 115, 45, 101, 97, 115, 116, 45, 49];
    let west_id = [117u8, 115, 45, 119, 101, 115, 116, 45, 50];
    let kind = production_query_core::native_kind_equality(
        expected_kind.as_slice(),
        expected_kind.as_slice(),
    );
    let account_a_match = production_query_core::native_kind_equality(
        account_a_id.as_slice(),
        account_a_id.as_slice(),
    );
    let account_b_match = production_query_core::native_kind_equality(
        account_b_id.as_slice(),
        account_b_id.as_slice(),
    );
    let east_match = production_query_core::native_kind_equality(
        east_id.as_slice(),
        east_id.as_slice(),
    );
    let west_match = production_query_core::native_kind_equality(
        west_id.as_slice(),
        west_id.as_slice(),
    );
    assert(kind);
    assert(account_a_match);
    assert(account_b_match);
    assert(east_match);
    assert(west_match);
    let account_a = fixture_row_is_safe(kind, account_a_match && east_match, true, true);
    let account_b = fixture_row_is_safe(kind, account_b_match && west_match, true, true);
    assert(account_a);
    assert(account_b);
    let first_complete = production_query_core::coverage_scope_step(false, true, true, true);
    let complete_fixture = production_query_core::coverage_scope_step(
        first_complete.0,
        first_complete.1,
        true,
        true,
    );
    let admitted = production_query_core::coverage_scope_result(
        complete_fixture.0,
        complete_fixture.1,
    );
    assert(admitted);

    let first_missing = production_query_core::coverage_scope_step(false, true, true, false);
    let adverse_fixture = production_query_core::coverage_scope_step(
        first_missing.0,
        first_missing.1,
        true,
        true,
    );
    let rejected = production_query_core::coverage_scope_result(
        adverse_fixture.0,
        adverse_fixture.1,
    );
    assert(!adverse_fixture.1);
    assert(!rejected);
    let hidden_by_missing_coverage = fixture_row_is_safe(
        kind,
        account_a_match && east_match,
        false,
        true,
    );
    let other_scope_remains_safe = fixture_row_is_safe(
        kind,
        account_b_match && west_match,
        true,
        true,
    );
    let wrong_east = production_query_core::native_kind_equality(
        west_id.as_slice(),
        east_id.as_slice(),
    );
    let wrong_account = production_query_core::native_kind_equality(
        account_a_id.as_slice(),
        account_b_id.as_slice(),
    );
    let wrong_region_match = (account_a_match && wrong_east) || (wrong_account && west_match);
    assert(!wrong_east);
    assert(!wrong_account);
    assert(!wrong_region_match);
    let wrong_region_cannot_match_account_a = fixture_row_is_safe(
        kind,
        wrong_region_match,
        true,
        true,
    );
    assert(!hidden_by_missing_coverage);
    assert(other_scope_remains_safe);
    assert(!wrong_region_cannot_match_account_a);
}

// These calls exercise the exact kind, account and Region gate inputs for each
// captured resource. Missing detail evidence remains supported by projection.
fn log_group_fixture_rows_pass_only_with_complete_scope_evidence() {
    let expected_kind = [
        65u8,
        87,
        83,
        58,
        58,
        76,
        111,
        103,
        115,
        58,
        58,
        76,
        111,
        103,
        71,
        114,
        111,
        117,
        112,
    ];
    let account_a_id = [49u8, 49, 49, 49, 49, 49, 49, 49, 49, 49, 49, 49];
    let account_b_id = [50u8, 50, 50, 50, 50, 50, 50, 50, 50, 50, 50, 50];
    let east_id = [117u8, 115, 45, 101, 97, 115, 116, 45, 49];
    let west_id = [117u8, 115, 45, 119, 101, 115, 116, 45, 50];
    let wrong_kind = [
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
    let kind = production_query_core::native_kind_equality(
        expected_kind.as_slice(),
        expected_kind.as_slice(),
    );
    let account_a_match = production_query_core::native_kind_equality(
        account_a_id.as_slice(),
        account_a_id.as_slice(),
    );
    let account_b_match = production_query_core::native_kind_equality(
        account_b_id.as_slice(),
        account_b_id.as_slice(),
    );
    let east_match = production_query_core::native_kind_equality(
        east_id.as_slice(),
        east_id.as_slice(),
    );
    let west_match = production_query_core::native_kind_equality(
        west_id.as_slice(),
        west_id.as_slice(),
    );
    assert(kind);
    assert(account_a_match);
    assert(account_b_match);
    assert(east_match);
    assert(west_match);
    let api = fixture_row_is_safe(kind, account_a_match && east_match, true, true);
    let worker = fixture_row_is_safe(kind, account_a_match && east_match, true, true);
    let audit = fixture_row_is_safe(kind, account_b_match && west_match, true, true);
    let metrics = fixture_row_is_safe(kind, account_b_match && west_match, true, true);
    let unknown_class = fixture_row_is_safe(kind, account_b_match && west_match, true, true);
    let unsupported_detail = fixture_row_is_safe(kind, account_b_match && west_match, true, false);
    let wrong_east = production_query_core::native_kind_equality(
        west_id.as_slice(),
        east_id.as_slice(),
    );
    let wrong_account = production_query_core::native_kind_equality(
        account_a_id.as_slice(),
        account_b_id.as_slice(),
    );
    let wrong_region_match = (account_a_match && wrong_east) || (wrong_account && west_match);
    assert(!wrong_east);
    assert(!wrong_account);
    assert(!wrong_region_match);
    let wrong_account_region = fixture_row_is_safe(kind, wrong_region_match, true, true);
    let wrong_native_kind_match = production_query_core::native_kind_equality(
        wrong_kind.as_slice(),
        expected_kind.as_slice(),
    );
    assert(!wrong_native_kind_match);
    let wrong_native_kind = fixture_row_is_safe(
        wrong_native_kind_match,
        account_a_match && east_match,
        true,
        true,
    );
    assert(api);
    assert(worker);
    assert(audit);
    assert(metrics);
    assert(unknown_class);
    assert(!unsupported_detail);
    assert(!wrong_account_region);
    assert(!wrong_native_kind);
}

fn native_log_group_kind_is_exact() {
    let expected = [
        65u8,
        87,
        83,
        58,
        58,
        76,
        111,
        103,
        115,
        58,
        58,
        76,
        111,
        103,
        71,
        114,
        111,
        117,
        112,
    ];
    let matching = [
        65u8,
        87,
        83,
        58,
        58,
        76,
        111,
        103,
        115,
        58,
        58,
        76,
        111,
        103,
        71,
        114,
        111,
        117,
        112,
    ];
    let wrong_case = [
        65u8,
        87,
        83,
        58,
        58,
        76,
        111,
        103,
        115,
        58,
        58,
        76,
        111,
        103,
        71,
        114,
        111,
        85,
        112,
    ];
    let exact_kind = production_query_core::native_kind_equality(
        matching.as_slice(),
        expected.as_slice(),
    );
    let wrong_kind = production_query_core::native_kind_equality(
        wrong_case.as_slice(),
        expected.as_slice(),
    );
    assert(exact_kind);
    assert(!wrong_kind);
}

fn repeated_log_group_identity_cannot_inflate_a_question_answer() {
    let fresh_identity = production_query_core::identity_repeat_is_consistent(false, false);
    let matching_repeat = production_query_core::identity_repeat_is_consistent(true, true);
    let conflicting_repeat = production_query_core::identity_repeat_is_consistent(true, false);
    let safe_projection = production_query_core::projection_is_safe(true, true, true, true, true);
    let incomplete_projection = production_query_core::projection_is_safe(
        true,
        true,
        false,
        true,
        true,
    );
    let wrong_subject_projection = production_query_core::projection_is_safe(
        false,
        true,
        true,
        true,
        true,
    );
    assert(fresh_identity);
    assert(matching_repeat);
    assert(!conflicting_repeat);
    assert(safe_projection);
    assert(!incomplete_projection);
    assert(!wrong_subject_projection);
}

fn main() {
}

} // verus!
