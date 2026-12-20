#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod production_query_core;
#[path = "../../crates/assessment/src/query/q03/decision.rs"]
mod production_count;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

fn complete_selected_scopes_admit_and_incomplete_scopes_reject() {
    let first = production_query_core::coverage_scope_step(false, true, true, true);
    assert(first.0);
    assert(first.1);

    let second = production_query_core::coverage_scope_step(first.0, first.1, true, true);
    assert(second.0);
    assert(second.1);
    let accepted = production_query_core::coverage_scope_result(second.0, second.1);
    assert(accepted);

    let incomplete = production_query_core::coverage_scope_step(false, true, true, false);
    assert(incomplete.0);
    assert(!incomplete.1);
    let incomplete_accepted = production_query_core::coverage_scope_result(
        incomplete.0,
        incomplete.1,
    );
    assert(!incomplete_accepted);

    let missing = production_query_core::coverage_scope_step(false, true, false, false);
    assert(!missing.0);
    assert(missing.1);
    let missing_accepted = production_query_core::coverage_scope_result(missing.0, missing.1);
    assert(!missing_accepted);
}

fn nonmatching_incomplete_scope_does_not_change_complete_selection() {
    let complete = production_query_core::coverage_scope_step(false, true, true, true);
    let nonmatching = production_query_core::coverage_scope_step(
        complete.0,
        complete.1,
        false,
        false,
    );
    assert(nonmatching.0);
    assert(nonmatching.1);
    let accepted = production_query_core::coverage_scope_result(nonmatching.0, nonmatching.1);
    assert(accepted);
}

fn scope_filters_are_a_conjunction() {
    let all_match = production_query_core::coverage_scope_matches(true, true, true);
    assert(all_match);
    let subject_mismatch = production_query_core::coverage_scope_matches(false, true, true);
    assert(!subject_mismatch);
    let account_mismatch = production_query_core::coverage_scope_matches(true, false, true);
    assert(!account_mismatch);
    let region_mismatch = production_query_core::coverage_scope_matches(true, true, false);
    assert(!region_mismatch);
}

fn backup_vault_kind_identity_is_exact() {
    let same_kind = production_query_core::native_kind_equality(
        NATIVE_KIND_BYTES.as_slice(),
        NATIVE_KIND_BYTES.as_slice(),
    );
    let different_kind = production_query_core::native_kind_equality(
        NATIVE_KIND_BYTES.as_slice(),
        CATALOG_KIND_BYTES.as_slice(),
    );
    assert(same_kind);
    assert(!different_kind);
}

fn identity_repeat_classification_preserves_dedup_actions() {
    let new_without_payload = production_query_core::classify_identity_repeat(false, false);
    let new_with_payload = production_query_core::classify_identity_repeat(false, true);
    let duplicate = production_query_core::classify_identity_repeat(true, true);
    let conflict = production_query_core::classify_identity_repeat(true, false);
    assert(new_without_payload == production_query_core::IdentityRepeat::New);
    assert(new_with_payload == production_query_core::IdentityRepeat::New);
    assert(duplicate == production_query_core::IdentityRepeat::Duplicate);
    assert(conflict == production_query_core::IdentityRepeat::Conflict);
}

fn projection_requires_each_safety_condition() {
    let all_safe = production_query_core::projection_is_safe(true, true, true, true, true);
    let wrong_subject = production_query_core::projection_is_safe(false, true, true, true, true);
    let invalid_contract = production_query_core::projection_is_safe(true, false, true, true, true);
    let incomplete_coverage = production_query_core::projection_is_safe(
        true,
        true,
        false,
        true,
        true,
    );
    let inconsistent_identity = production_query_core::projection_is_safe(
        true,
        true,
        true,
        false,
        true,
    );
    let unsupported_detail = production_query_core::projection_is_safe(
        true,
        true,
        true,
        true,
        false,
    );
    assert(all_safe);
    assert(!wrong_subject);
    assert(!invalid_contract);
    assert(!incomplete_coverage);
    assert(!inconsistent_identity);
    assert(!unsupported_detail);
}

const ACCOUNT_A: &'static str = "111111111111";
const ACCOUNT_B: &'static str = "222222222222";
const EAST: &'static str = "us-east-1";
const WEST: &'static str = "us-west-2";
const KIND: &'static str = "AWS::Backup::BackupVault";
const NATIVE_KIND_BYTES: [u8; 25] = [
    97, 119, 115, 58, 58, 98, 97, 99, 107, 117, 112, 58, 58, 98, 97, 99, 107, 117, 112,
    95, 118, 97, 117, 108, 116,
];
const CATALOG_KIND_BYTES: [u8; 24] = [
    65, 87, 83, 58, 58, 66, 97, 99, 107, 117, 112, 58, 58, 66, 97, 99, 107, 117, 112, 86,
    97, 117, 108, 116,
];
const VAULT_A_STANDARD: &'static str =
    "arn:aws:backup:us-east-1:111111111111:backup-vault:vault-a-standard";
const VAULT_A_ISOLATED: &'static str =
    "arn:aws:backup:us-east-1:111111111111:backup-vault:vault-a-isolated";
const VAULT_A_UNCLASSIFIED: &'static str =
    "arn:aws:backup:us-east-1:111111111111:backup-vault:vault-a-unclassified";
const VAULT_B_STANDARD: &'static str =
    "arn:aws:backup:us-west-2:222222222222:backup-vault:vault-b-standard";
const VAULT_B_UNKNOWN: &'static str =
    "arn:aws:backup:us-west-2:222222222222:backup-vault:vault-b-unknown";

// Every projected field comes from the production row API. Backup
// vaults do not group an absent VaultType as an observed null state.
fn fixture_row(
    account_id: &'static str,
    region: &'static str,
    resource_id: &'static str,
    state: Option<&'static str>,
    detail: production_query_core::CapturedDetail,
) -> (row: production_query_core::InventoryRow<'static>)
    ensures
        row.account_id@ == account_id@,
        row.region@ == region@,
        row.kind@ == KIND@,
        row.resource_id@ == resource_id@,
        production_query_core::optional_text_matches(row.state, state),
        row.state_observed == production_query_core::text_state_observed_spec(
            state,
            production_query_core::detail_complete_spec(detail),
            false,
        ),
        row.details_complete == production_query_core::detail_complete_spec(detail),
        production_query_core::optional_text_matches(
            row.detail_missing_reason,
            production_query_core::detail_reason_spec(detail),
        ),
{
    let complete = production_query_core::project_detail(detail).complete;
    let projected_state = production_query_core::project_text_state(state, complete, false);
    production_query_core::project_inventory_row(
        account_id,
        region,
        KIND,
        resource_id,
        projected_state,
        detail,
    )
}

struct FixtureRows {
    standard_a: production_query_core::InventoryRow<'static>,
    isolated_a: production_query_core::InventoryRow<'static>,
    unclassified_a: production_query_core::InventoryRow<'static>,
    standard_b: production_query_core::InventoryRow<'static>,
    unknown_b: production_query_core::InventoryRow<'static>,
}

fn fixture_rows() -> (rows: FixtureRows)
    ensures
        rows.standard_a.account_id@ == ACCOUNT_A@,
        rows.standard_a.region@ == EAST@,
        rows.standard_a.kind@ == KIND@,
        rows.standard_a.resource_id@ == VAULT_A_STANDARD@,
        production_query_core::optional_text_matches(rows.standard_a.state, Some("BACKUP_VAULT")),
        rows.standard_a.state_observed,
        rows.standard_a.details_complete,
        production_query_core::optional_text_matches(rows.standard_a.detail_missing_reason, None),
        rows.isolated_a.account_id@ == ACCOUNT_A@,
        rows.isolated_a.region@ == EAST@,
        rows.isolated_a.kind@ == KIND@,
        rows.isolated_a.resource_id@ == VAULT_A_ISOLATED@,
        production_query_core::optional_text_matches(
            rows.isolated_a.state,
            Some("LOGICALLY_AIR_GAPPED_BACKUP_VAULT"),
        ),
        rows.isolated_a.state_observed,
        !rows.isolated_a.details_complete,
        production_query_core::optional_text_matches(
            rows.isolated_a.detail_missing_reason,
            Some("truncated"),
        ),
        rows.unclassified_a.account_id@ == ACCOUNT_A@,
        rows.unclassified_a.region@ == EAST@,
        rows.unclassified_a.kind@ == KIND@,
        rows.unclassified_a.resource_id@ == VAULT_A_UNCLASSIFIED@,
        production_query_core::optional_text_matches(rows.unclassified_a.state, None),
        !rows.unclassified_a.state_observed,
        rows.unclassified_a.details_complete,
        production_query_core::optional_text_matches(
            rows.unclassified_a.detail_missing_reason,
            None,
        ),
        rows.standard_b.account_id@ == ACCOUNT_B@,
        rows.standard_b.region@ == WEST@,
        rows.standard_b.kind@ == KIND@,
        rows.standard_b.resource_id@ == VAULT_B_STANDARD@,
        production_query_core::optional_text_matches(rows.standard_b.state, Some("BACKUP_VAULT")),
        rows.standard_b.state_observed,
        !rows.standard_b.details_complete,
        production_query_core::optional_text_matches(
            rows.standard_b.detail_missing_reason,
            Some("decode_failed"),
        ),
        rows.unknown_b.account_id@ == ACCOUNT_B@,
        rows.unknown_b.region@ == WEST@,
        rows.unknown_b.kind@ == KIND@,
        rows.unknown_b.resource_id@ == VAULT_B_UNKNOWN@,
        production_query_core::optional_text_matches(rows.unknown_b.state, None),
        !rows.unknown_b.state_observed,
        !rows.unknown_b.details_complete,
        production_query_core::optional_text_matches(
            rows.unknown_b.detail_missing_reason,
            Some("not_captured"),
        ),
{
    FixtureRows {
        standard_a: fixture_row(
            ACCOUNT_A,
            EAST,
            VAULT_A_STANDARD,
            Some("BACKUP_VAULT"),
            production_query_core::CapturedDetail::Complete,
        ),
        isolated_a: fixture_row(
            ACCOUNT_A,
            EAST,
            VAULT_A_ISOLATED,
            Some("LOGICALLY_AIR_GAPPED_BACKUP_VAULT"),
            production_query_core::CapturedDetail::Missing(
                production_query_core::DetailMissingReason::Truncated,
            ),
        ),
        unclassified_a: fixture_row(
            ACCOUNT_A,
            EAST,
            VAULT_A_UNCLASSIFIED,
            None,
            production_query_core::CapturedDetail::Complete,
        ),
        standard_b: fixture_row(
            ACCOUNT_B,
            WEST,
            VAULT_B_STANDARD,
            Some("BACKUP_VAULT"),
            production_query_core::CapturedDetail::Missing(
                production_query_core::DetailMissingReason::DecodeFailed,
            ),
        ),
        unknown_b: fixture_row(
            ACCOUNT_B,
            WEST,
            VAULT_B_UNKNOWN,
            None,
            production_query_core::CapturedDetail::Missing(
                production_query_core::DetailMissingReason::NotCaptured,
            ),
        ),
    }
}

fn identifiers_are_the_exact_five_native_backup_vault_rows() {
    let rows = fixture_rows();
    assert(rows.standard_a.account_id@ == ACCOUNT_A@ && rows.standard_a.region@ == EAST@);
    assert(rows.standard_a.resource_id@ == VAULT_A_STANDARD@);
    assert(rows.isolated_a.account_id@ == ACCOUNT_A@ && rows.isolated_a.region@ == EAST@);
    assert(rows.isolated_a.resource_id@ == VAULT_A_ISOLATED@);
    assert(rows.unclassified_a.account_id@ == ACCOUNT_A@ && rows.unclassified_a.region@ == EAST@);
    assert(rows.unclassified_a.resource_id@ == VAULT_A_UNCLASSIFIED@);
    assert(rows.standard_b.account_id@ == ACCOUNT_B@ && rows.standard_b.region@ == WEST@);
    assert(rows.standard_b.resource_id@ == VAULT_B_STANDARD@);
    assert(rows.unknown_b.account_id@ == ACCOUNT_B@ && rows.unknown_b.region@ == WEST@);
    assert(rows.unknown_b.resource_id@ == VAULT_B_UNKNOWN@);
    assert(rows.standard_a.kind@ == KIND@ && rows.isolated_a.kind@ == KIND@);
    assert(rows.unclassified_a.kind@ == KIND@ && rows.standard_b.kind@ == KIND@);
    assert(rows.unknown_b.kind@ == KIND@);
    assert(production_count::sql_typed_equality(
        production_count::SqlValue::Text(rows.standard_a.kind),
        production_count::SqlValue::Text(KIND),
    ) == production_count::SqlEquality::Equal);
    assert(production_count::sql_typed_equality(
        production_count::SqlValue::Text(rows.isolated_a.kind),
        production_count::SqlValue::Text(KIND),
    ) == production_count::SqlEquality::Equal);
    assert(production_count::sql_typed_equality(
        production_count::SqlValue::Text(rows.unclassified_a.kind),
        production_count::SqlValue::Text(KIND),
    ) == production_count::SqlEquality::Equal);
    assert(production_count::sql_typed_equality(
        production_count::SqlValue::Text(rows.standard_b.kind),
        production_count::SqlValue::Text(KIND),
    ) == production_count::SqlEquality::Equal);
    assert(production_count::sql_typed_equality(
        production_count::SqlValue::Text(rows.unknown_b.kind),
        production_count::SqlValue::Text(KIND),
    ) == production_count::SqlEquality::Equal);
}

fn count_by_account_is_exactly_three_and_two() {
    let rows = fixture_rows();
    let a_first = production_count::counted_row_step(0, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.standard_a.account_id), production_count::SqlValue::Text(ACCOUNT_A))));
    let a_second = match a_first {
        Ok(count) => production_count::counted_row_step(count, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.isolated_a.account_id), production_count::SqlValue::Text(ACCOUNT_A)))),
        Err(()) => Err(()),
    };
    let a_third = match a_second {
        Ok(count) => production_count::counted_row_step(count, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.unclassified_a.account_id), production_count::SqlValue::Text(ACCOUNT_A)))),
        Err(()) => Err(()),
    };
    let a_fourth = match a_third {
        Ok(count) => production_count::counted_row_step(count, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.standard_b.account_id), production_count::SqlValue::Text(ACCOUNT_A)))),
        Err(()) => Err(()),
    };
    let a_fifth = match a_fourth {
        Ok(count) => production_count::counted_row_step(count, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.unknown_b.account_id), production_count::SqlValue::Text(ACCOUNT_A)))),
        Err(()) => Err(()),
    };
    let b_first = production_count::counted_row_step(0, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.standard_a.account_id), production_count::SqlValue::Text(ACCOUNT_B))));
    let b_second = match b_first {
        Ok(count) => production_count::counted_row_step(count, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.isolated_a.account_id), production_count::SqlValue::Text(ACCOUNT_B)))),
        Err(()) => Err(()),
    };
    let b_third = match b_second {
        Ok(count) => production_count::counted_row_step(count, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.unclassified_a.account_id), production_count::SqlValue::Text(ACCOUNT_B)))),
        Err(()) => Err(()),
    };
    let b_fourth = match b_third {
        Ok(count) => production_count::counted_row_step(count, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.standard_b.account_id), production_count::SqlValue::Text(ACCOUNT_B)))),
        Err(()) => Err(()),
    };
    let b_fifth = match b_fourth {
        Ok(count) => production_count::counted_row_step(count, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.unknown_b.account_id), production_count::SqlValue::Text(ACCOUNT_B)))),
        Err(()) => Err(()),
    };
    assert(a_fifth == Ok(3));
    assert(b_fifth == Ok(2));
}

fn count_by_region_is_exactly_three_and_two() {
    let rows = fixture_rows();
    let east_first = production_count::counted_row_step(0, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.standard_a.region), production_count::SqlValue::Text(EAST))));
    let east_second = match east_first {
        Ok(count) => production_count::counted_row_step(count, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.isolated_a.region), production_count::SqlValue::Text(EAST)))),
        Err(()) => Err(()),
    };
    let east_third = match east_second {
        Ok(count) => production_count::counted_row_step(count, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.unclassified_a.region), production_count::SqlValue::Text(EAST)))),
        Err(()) => Err(()),
    };
    let east_fourth = match east_third {
        Ok(count) => production_count::counted_row_step(count, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.standard_b.region), production_count::SqlValue::Text(EAST)))),
        Err(()) => Err(()),
    };
    let east_fifth = match east_fourth {
        Ok(count) => production_count::counted_row_step(count, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.unknown_b.region), production_count::SqlValue::Text(EAST)))),
        Err(()) => Err(()),
    };
    let west_first = production_count::counted_row_step(0, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.standard_a.region), production_count::SqlValue::Text(WEST))));
    let west_second = match west_first {
        Ok(count) => production_count::counted_row_step(count, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.isolated_a.region), production_count::SqlValue::Text(WEST)))),
        Err(()) => Err(()),
    };
    let west_third = match west_second {
        Ok(count) => production_count::counted_row_step(count, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.unclassified_a.region), production_count::SqlValue::Text(WEST)))),
        Err(()) => Err(()),
    };
    let west_fourth = match west_third {
        Ok(count) => production_count::counted_row_step(count, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.standard_b.region), production_count::SqlValue::Text(WEST)))),
        Err(()) => Err(()),
    };
    let west_fifth = match west_fourth {
        Ok(count) => production_count::counted_row_step(count, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.unknown_b.region), production_count::SqlValue::Text(WEST)))),
        Err(()) => Err(()),
    };
    assert(east_fifth == Ok(3));
    assert(west_fifth == Ok(2));
}

fn optional_text_sql_value(value: Option<&str>) -> (result: production_count::SqlValue<'_>)
    ensures
        match (value, result) {
            (Some(text), production_count::SqlValue::Text(actual)) => actual@ == text@,
            (None, production_count::SqlValue::Null) => true,
            _ => false,
        },
{
    match value {
        Some(text) => production_count::SqlValue::Text(text),
        None => production_count::SqlValue::Null,
    }
}

fn membership_count_value(matches: bool) -> (value: production_count::SqlValue<'static>)
    ensures
        value == if matches {
            production_count::SqlValue::Integer(1)
        } else {
            production_count::SqlValue::Null
        },
{
    if matches {
        production_count::SqlValue::Integer(1)
    } else {
        production_count::SqlValue::Null
    }
}

fn state_groups_are_exactly_three_and_exclude_unobserved_vault_types() {
    let rows = fixture_rows();
    let standard_a_kind = production_count::sql_typed_equality(
        production_count::SqlValue::Text(rows.standard_a.kind),
        production_count::SqlValue::Text(KIND),
    );
    let isolated_a_kind = production_count::sql_typed_equality(
        production_count::SqlValue::Text(rows.isolated_a.kind),
        production_count::SqlValue::Text(KIND),
    );
    let unclassified_a_kind = production_count::sql_typed_equality(
        production_count::SqlValue::Text(rows.unclassified_a.kind),
        production_count::SqlValue::Text(KIND),
    );
    let standard_b_kind = production_count::sql_typed_equality(
        production_count::SqlValue::Text(rows.standard_b.kind),
        production_count::SqlValue::Text(KIND),
    );
    let unknown_b_kind = production_count::sql_typed_equality(
        production_count::SqlValue::Text(rows.unknown_b.kind),
        production_count::SqlValue::Text(KIND),
    );
    assert(production_count::filter_row_admission(production_count::SqlValue::Boolean(
        standard_a_kind == production_count::SqlEquality::Equal,
    )) == Ok(true));
    assert(production_count::filter_row_admission(production_count::SqlValue::Boolean(
        isolated_a_kind == production_count::SqlEquality::Equal,
    )) == Ok(true));
    assert(production_count::filter_row_admission(production_count::SqlValue::Boolean(
        unclassified_a_kind == production_count::SqlEquality::Equal,
    )) == Ok(true));
    assert(production_count::filter_row_admission(production_count::SqlValue::Boolean(
        standard_b_kind == production_count::SqlEquality::Equal,
    )) == Ok(true));
    assert(production_count::filter_row_admission(production_count::SqlValue::Boolean(
        unknown_b_kind == production_count::SqlEquality::Equal,
    )) == Ok(true));

    let a_standard_first = production_count::counted_row_step(0, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.standard_a.account_id), production_count::SqlValue::Text(ACCOUNT_A)) && production_count::group_key_component_equal(production_count::SqlValue::Text(rows.standard_a.region), production_count::SqlValue::Text(EAST)) && production_count::group_key_component_equal(optional_text_sql_value(rows.standard_a.state), production_count::SqlValue::Text("BACKUP_VAULT"))));
    let a_standard_second = match a_standard_first {
        Ok(count) => production_count::counted_row_step(count, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.isolated_a.account_id), production_count::SqlValue::Text(ACCOUNT_A)) && production_count::group_key_component_equal(production_count::SqlValue::Text(rows.isolated_a.region), production_count::SqlValue::Text(EAST)) && production_count::group_key_component_equal(optional_text_sql_value(rows.isolated_a.state), production_count::SqlValue::Text("BACKUP_VAULT")))),
        Err(()) => Err(()),
    };
    let a_standard_third = match a_standard_second {
        Ok(count) => production_count::counted_row_step(count, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.unclassified_a.account_id), production_count::SqlValue::Text(ACCOUNT_A)) && production_count::group_key_component_equal(production_count::SqlValue::Text(rows.unclassified_a.region), production_count::SqlValue::Text(EAST)) && production_count::group_key_component_equal(optional_text_sql_value(rows.unclassified_a.state), production_count::SqlValue::Text("BACKUP_VAULT")))),
        Err(()) => Err(()),
    };
    let a_standard_fourth = match a_standard_third {
        Ok(count) => production_count::counted_row_step(count, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.standard_b.account_id), production_count::SqlValue::Text(ACCOUNT_A)) && production_count::group_key_component_equal(production_count::SqlValue::Text(rows.standard_b.region), production_count::SqlValue::Text(EAST)) && production_count::group_key_component_equal(optional_text_sql_value(rows.standard_b.state), production_count::SqlValue::Text("BACKUP_VAULT")))),
        Err(()) => Err(()),
    };
    let a_standard_fifth = match a_standard_fourth {
        Ok(count) => production_count::counted_row_step(count, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.unknown_b.account_id), production_count::SqlValue::Text(ACCOUNT_A)) && production_count::group_key_component_equal(production_count::SqlValue::Text(rows.unknown_b.region), production_count::SqlValue::Text(EAST)) && production_count::group_key_component_equal(optional_text_sql_value(rows.unknown_b.state), production_count::SqlValue::Text("BACKUP_VAULT")))),
        Err(()) => Err(()),
    };

    let a_isolated_first = production_count::counted_row_step(0, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.standard_a.account_id), production_count::SqlValue::Text(ACCOUNT_A)) && production_count::group_key_component_equal(production_count::SqlValue::Text(rows.standard_a.region), production_count::SqlValue::Text(EAST)) && production_count::group_key_component_equal(optional_text_sql_value(rows.standard_a.state), production_count::SqlValue::Text("LOGICALLY_AIR_GAPPED_BACKUP_VAULT"))));
    let a_isolated_second = match a_isolated_first {
        Ok(count) => production_count::counted_row_step(count, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.isolated_a.account_id), production_count::SqlValue::Text(ACCOUNT_A)) && production_count::group_key_component_equal(production_count::SqlValue::Text(rows.isolated_a.region), production_count::SqlValue::Text(EAST)) && production_count::group_key_component_equal(optional_text_sql_value(rows.isolated_a.state), production_count::SqlValue::Text("LOGICALLY_AIR_GAPPED_BACKUP_VAULT")))),
        Err(()) => Err(()),
    };
    let a_isolated_third = match a_isolated_second {
        Ok(count) => production_count::counted_row_step(count, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.unclassified_a.account_id), production_count::SqlValue::Text(ACCOUNT_A)) && production_count::group_key_component_equal(production_count::SqlValue::Text(rows.unclassified_a.region), production_count::SqlValue::Text(EAST)) && production_count::group_key_component_equal(optional_text_sql_value(rows.unclassified_a.state), production_count::SqlValue::Text("LOGICALLY_AIR_GAPPED_BACKUP_VAULT")))),
        Err(()) => Err(()),
    };
    let a_isolated_fourth = match a_isolated_third {
        Ok(count) => production_count::counted_row_step(count, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.standard_b.account_id), production_count::SqlValue::Text(ACCOUNT_A)) && production_count::group_key_component_equal(production_count::SqlValue::Text(rows.standard_b.region), production_count::SqlValue::Text(EAST)) && production_count::group_key_component_equal(optional_text_sql_value(rows.standard_b.state), production_count::SqlValue::Text("LOGICALLY_AIR_GAPPED_BACKUP_VAULT")))),
        Err(()) => Err(()),
    };
    let a_isolated_fifth = match a_isolated_fourth {
        Ok(count) => production_count::counted_row_step(count, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.unknown_b.account_id), production_count::SqlValue::Text(ACCOUNT_A)) && production_count::group_key_component_equal(production_count::SqlValue::Text(rows.unknown_b.region), production_count::SqlValue::Text(EAST)) && production_count::group_key_component_equal(optional_text_sql_value(rows.unknown_b.state), production_count::SqlValue::Text("LOGICALLY_AIR_GAPPED_BACKUP_VAULT")))),
        Err(()) => Err(()),
    };

    let b_standard_first = production_count::counted_row_step(0, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.standard_a.account_id), production_count::SqlValue::Text(ACCOUNT_B)) && production_count::group_key_component_equal(production_count::SqlValue::Text(rows.standard_a.region), production_count::SqlValue::Text(WEST)) && production_count::group_key_component_equal(optional_text_sql_value(rows.standard_a.state), production_count::SqlValue::Text("BACKUP_VAULT"))));
    let b_standard_second = match b_standard_first {
        Ok(count) => production_count::counted_row_step(count, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.isolated_a.account_id), production_count::SqlValue::Text(ACCOUNT_B)) && production_count::group_key_component_equal(production_count::SqlValue::Text(rows.isolated_a.region), production_count::SqlValue::Text(WEST)) && production_count::group_key_component_equal(optional_text_sql_value(rows.isolated_a.state), production_count::SqlValue::Text("BACKUP_VAULT")))),
        Err(()) => Err(()),
    };
    let b_standard_third = match b_standard_second {
        Ok(count) => production_count::counted_row_step(count, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.unclassified_a.account_id), production_count::SqlValue::Text(ACCOUNT_B)) && production_count::group_key_component_equal(production_count::SqlValue::Text(rows.unclassified_a.region), production_count::SqlValue::Text(WEST)) && production_count::group_key_component_equal(optional_text_sql_value(rows.unclassified_a.state), production_count::SqlValue::Text("BACKUP_VAULT")))),
        Err(()) => Err(()),
    };
    let b_standard_fourth = match b_standard_third {
        Ok(count) => production_count::counted_row_step(count, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.standard_b.account_id), production_count::SqlValue::Text(ACCOUNT_B)) && production_count::group_key_component_equal(production_count::SqlValue::Text(rows.standard_b.region), production_count::SqlValue::Text(WEST)) && production_count::group_key_component_equal(optional_text_sql_value(rows.standard_b.state), production_count::SqlValue::Text("BACKUP_VAULT")))),
        Err(()) => Err(()),
    };
    let b_standard_fifth = match b_standard_fourth {
        Ok(count) => production_count::counted_row_step(count, membership_count_value(production_count::group_key_component_equal(production_count::SqlValue::Text(rows.unknown_b.account_id), production_count::SqlValue::Text(ACCOUNT_B)) && production_count::group_key_component_equal(production_count::SqlValue::Text(rows.unknown_b.region), production_count::SqlValue::Text(WEST)) && production_count::group_key_component_equal(optional_text_sql_value(rows.unknown_b.state), production_count::SqlValue::Text("BACKUP_VAULT")))),
        Err(()) => Err(()),
    };
    assert(a_standard_fifth == Ok(1));
    assert(a_isolated_fifth == Ok(1));
    assert(b_standard_fifth == Ok(1));
    assert(!rows.unclassified_a.state_observed && !rows.unknown_b.state_observed);
}

fn missing_details_are_exactly_truncated_decode_failed_and_not_captured() {
    let rows = fixture_rows();
    assert(rows.standard_a.details_complete && rows.unclassified_a.details_complete);
    assert(!rows.isolated_a.details_complete);
    assert(!rows.standard_b.details_complete && !rows.unknown_b.details_complete);
    assert(production_count::sql_typed_equality(
        optional_text_sql_value(rows.standard_a.detail_missing_reason),
        production_count::SqlValue::Null,
    ) == production_count::SqlEquality::Null);
    assert(production_count::sql_typed_equality(
        optional_text_sql_value(rows.unclassified_a.detail_missing_reason),
        production_count::SqlValue::Null,
    ) == production_count::SqlEquality::Null);
    assert(production_count::sql_typed_equality(
        optional_text_sql_value(rows.isolated_a.detail_missing_reason),
        production_count::SqlValue::Text("truncated"),
    ) == production_count::SqlEquality::Equal);
    assert(production_count::sql_typed_equality(
        optional_text_sql_value(rows.standard_b.detail_missing_reason),
        production_count::SqlValue::Text("decode_failed"),
    ) == production_count::SqlEquality::Equal);
    assert(production_count::sql_typed_equality(
        optional_text_sql_value(rows.unknown_b.detail_missing_reason),
        production_count::SqlValue::Text("not_captured"),
    ) == production_count::SqlEquality::Equal);
    assert(rows.isolated_a.account_id@ == ACCOUNT_A@ && rows.isolated_a.region@ == EAST@);
    assert(rows.isolated_a.resource_id@ == VAULT_A_ISOLATED@);
    assert(rows.standard_b.account_id@ == ACCOUNT_B@ && rows.standard_b.region@ == WEST@);
    assert(rows.standard_b.resource_id@ == VAULT_B_STANDARD@);
    assert(rows.unknown_b.account_id@ == ACCOUNT_B@ && rows.unknown_b.region@ == WEST@);
    assert(rows.unknown_b.resource_id@ == VAULT_B_UNKNOWN@);
}

fn removed_account_scope_rejects_without_cross_account_recovery() {
    assert(production_query_core::require_scope_index(None)
        == Err(production_query_core::ScopeLookupError::MissingScope));
    assert(production_query_core::require_scope_index(Some(7)) == Ok(7));
    let kind = [
        65u8, 87, 83, 58, 58, 66, 97, 99, 107, 117, 112, 58, 58, 66, 97, 99, 107, 117,
        112, 86, 97, 117, 108, 116,
    ];
    let account_a = [49u8; 12];
    let account_b = [50u8; 12];
    let east = [117u8, 115, 45, 101, 97, 115, 116, 45, 49];
    let west = [117u8, 115, 45, 119, 101, 115, 116, 45, 50];
    let partial_a = production_query_core::new_coverage_scope(
        kind.as_slice(),
        account_a.as_slice(),
        east.as_slice(),
    );
    let complete_b = production_query_core::new_coverage_scope(
        kind.as_slice(),
        account_b.as_slice(),
        west.as_slice(),
    );
    let a_unfiltered = production_query_core::coverage_scope_matches_bytes(
        partial_a,
        kind.as_slice(),
        None,
        None,
    );
    let b_unfiltered = production_query_core::coverage_scope_matches_bytes(
        complete_b,
        kind.as_slice(),
        None,
        None,
    );
    let after_a = production_query_core::coverage_scope_step(false, true, a_unfiltered, false);
    let after_b = production_query_core::coverage_scope_step(
        after_a.0,
        after_a.1,
        b_unfiltered,
        true,
    );
    let unfiltered_admitted = production_query_core::coverage_scope_result(after_b.0, after_b.1);
    assert(a_unfiltered && b_unfiltered);
    assert(!unfiltered_admitted);
    let a_for_a = production_query_core::coverage_scope_matches_bytes(
        partial_a,
        kind.as_slice(),
        Some(account_a.as_slice()),
        Some(east.as_slice()),
    );
    let b_for_a = production_query_core::coverage_scope_matches_bytes(
        complete_b,
        kind.as_slice(),
        Some(account_a.as_slice()),
        Some(east.as_slice()),
    );
    let after_a_filter = production_query_core::coverage_scope_step(false, true, a_for_a, false);
    let after_b_filter = production_query_core::coverage_scope_step(
        after_a_filter.0,
        after_a_filter.1,
        b_for_a,
        true,
    );
    let a_filtered_admitted = production_query_core::coverage_scope_result(
        after_b_filter.0,
        after_b_filter.1,
    );
    assert(a_for_a && !b_for_a);
    assert(!a_filtered_admitted);
    let a_for_b = production_query_core::coverage_scope_matches_bytes(
        partial_a,
        kind.as_slice(),
        Some(account_b.as_slice()),
        Some(west.as_slice()),
    );
    let b_for_b = production_query_core::coverage_scope_matches_bytes(
        complete_b,
        kind.as_slice(),
        Some(account_b.as_slice()),
        Some(west.as_slice()),
    );
    let after_a_recovered = production_query_core::coverage_scope_step(false, true, a_for_b, false);
    let after_b_recovered = production_query_core::coverage_scope_step(
        after_a_recovered.0,
        after_a_recovered.1,
        b_for_b,
        true,
    );
    let b_filtered_admitted = production_query_core::coverage_scope_result(
        after_b_recovered.0,
        after_b_recovered.1,
    );
    assert(!a_for_b && b_for_b);
    assert(b_filtered_admitted);
}

fn safe_projection_publishes_row_and_unsafe_publishes_none() {
    let row = fixture_row(
        ACCOUNT_A,
        EAST,
        VAULT_A_STANDARD,
        Some("BACKUP_VAULT"),
        production_query_core::CapturedDetail::Complete,
    );
    assert(row.account_id@ == ACCOUNT_A@ && row.region@ == EAST@);
    assert(row.kind@ == KIND@ && row.resource_id@ == VAULT_A_STANDARD@);
    assert(production_query_core::optional_text_matches(row.state, Some("BACKUP_VAULT")));
    assert(row.state_observed && row.details_complete);
    let suppressed = production_query_core::published_row(false, Some(row));
    let published = production_query_core::published_row(true, Some(row));
    assert(suppressed.is_none());
    assert(published.is_some());
}

fn main() {
}

} // verus!
