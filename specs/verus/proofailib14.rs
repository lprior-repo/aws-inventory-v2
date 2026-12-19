#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/query/q03/decision.rs"]
mod production_count;
#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod production_query_core;
#[path = "../../crates/assessment/src/query/library/ailib14_core.rs"]
mod topic_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

const ACCOUNT_A: &'static str = "111111111111";
const ACCOUNT_B: &'static str = "222222222222";
const EAST: &'static str = "us-east-1";
const WEST: &'static str = "us-west-2";
const KIND: &'static str = "AWS::SNS::Topic";
const ARN_A_STANDARD: &'static str = "arn:aws:sns:us-east-1:111111111111:orders";
const ARN_A_FIFO: &'static str = "arn:aws:sns:us-east-1:111111111111:events.fifo";
const ARN_B_FIFO: &'static str = "arn:aws:sns:us-west-2:222222222222:orders.fifo";
const ARN_B_UNOBSERVED: &'static str = "arn:aws:sns:us-west-2:222222222222:audit";
const ARN_B_UNKNOWN: &'static str = "arn:aws:sns:us-west-2:222222222222:pending";

// Fixture construction only: every projected value comes from the common core.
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
            true,
        ),
        row.details_complete == production_query_core::detail_complete_spec(detail),
        production_query_core::optional_text_matches(
            row.detail_missing_reason,
            production_query_core::detail_reason_spec(detail),
        ),
{
    let projected_detail = production_query_core::project_detail(detail);
    let projected_state = production_query_core::project_text_state(
        state,
        projected_detail.complete,
        true,
    );
    production_query_core::project_inventory_row(
        account_id,
        region,
        KIND,
        resource_id,
        projected_state,
        detail,
    )
}

fn topic_pack_registers_five_questions() {
    assert(topic_core::PACK_NUMBER == 14);
    assert(topic_core::QUESTION_COUNT == 5);
    assert(topic_core::IDENTIFIERS_ID == 141);
    assert(topic_core::COUNT_BY_ACCOUNT_ID == 142);
    assert(topic_core::COUNT_BY_REGION_ID == 143);
    assert(topic_core::BY_STATE_ID == 144);
    assert(topic_core::MISSING_DETAILS_ID == 145);
}

fn topic_identifiers_are_the_exact_ordered_fixture_rows() {
    let a_fifo = fixture_row(ACCOUNT_A, EAST, ARN_A_FIFO, Some("fifo"),
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::Truncated));
    let a_standard = fixture_row(ACCOUNT_A, EAST, ARN_A_STANDARD, Some("standard"),
        production_query_core::CapturedDetail::Complete);
    let b_unobserved = fixture_row(ACCOUNT_B, WEST, ARN_B_UNOBSERVED, None,
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::NotCaptured));
    let b_fifo = fixture_row(ACCOUNT_B, WEST, ARN_B_FIFO, Some("fifo"),
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::DecodeFailed));
    let b_unknown = fixture_row(ACCOUNT_B, WEST, ARN_B_UNKNOWN, None,
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::Truncated));

    assert(a_fifo.account_id@ == ACCOUNT_A@ && a_fifo.region@ == EAST@
        && a_fifo.resource_id@ == ARN_A_FIFO@);
    assert(a_standard.account_id@ == ACCOUNT_A@ && a_standard.region@ == EAST@
        && a_standard.resource_id@ == ARN_A_STANDARD@);
    assert(b_unobserved.account_id@ == ACCOUNT_B@ && b_unobserved.region@ == WEST@
        && b_unobserved.resource_id@ == ARN_B_UNOBSERVED@);
    assert(b_fifo.account_id@ == ACCOUNT_B@ && b_fifo.region@ == WEST@
        && b_fifo.resource_id@ == ARN_B_FIFO@);
    assert(b_unknown.account_id@ == ACCOUNT_B@ && b_unknown.region@ == WEST@
        && b_unknown.resource_id@ == ARN_B_UNKNOWN@);

    let kind_equality = production_count::sql_typed_equality(
        production_count::SqlValue::Text(a_fifo.kind),
        production_count::SqlValue::Text(KIND),
    );
    let admitted = match kind_equality {
        production_count::SqlEquality::Equal => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(true)),
        production_count::SqlEquality::NotEqual => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(false)),
        production_count::SqlEquality::Null => production_count::filter_row_admission(
            production_count::SqlValue::Null),
        production_count::SqlEquality::TypeMismatch => Err(()),
    };
    let published = production_query_core::published_row(true, Some(a_fifo));
    assert(admitted == Ok(true));
    assert(published.is_some());
}

fn topic_account_counts_are_exact_and_scope_owned() {
    let a_fifo = fixture_row(ACCOUNT_A, EAST, ARN_A_FIFO, Some("fifo"),
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::Truncated));
    let a_standard = fixture_row(ACCOUNT_A, EAST, ARN_A_STANDARD, Some("standard"),
        production_query_core::CapturedDetail::Complete);
    let b_fifo = fixture_row(ACCOUNT_B, WEST, ARN_B_FIFO, Some("fifo"),
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::DecodeFailed));
    let b_unobserved = fixture_row(ACCOUNT_B, WEST, ARN_B_UNOBSERVED, None,
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::NotCaptured));
    let b_unknown = fixture_row(ACCOUNT_B, WEST, ARN_B_UNKNOWN, None,
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::Truncated));

    let a_fifo_owned = production_count::group_key_component_equal(
        production_count::SqlValue::Text(a_fifo.account_id),
        production_count::SqlValue::Text(ACCOUNT_A));
    let a_standard_owned = production_count::group_key_component_equal(
        production_count::SqlValue::Text(a_standard.account_id),
        production_count::SqlValue::Text(ACCOUNT_A));
    let b_fifo_owned = production_count::group_key_component_equal(
        production_count::SqlValue::Text(b_fifo.account_id),
        production_count::SqlValue::Text(ACCOUNT_B));
    let b_unobserved_owned = production_count::group_key_component_equal(
        production_count::SqlValue::Text(b_unobserved.account_id),
        production_count::SqlValue::Text(ACCOUNT_B));
    let b_unknown_owned = production_count::group_key_component_equal(
        production_count::SqlValue::Text(b_unknown.account_id),
        production_count::SqlValue::Text(ACCOUNT_B));
    let cross_account = production_count::group_key_component_equal(
        production_count::SqlValue::Text(b_fifo.account_id),
        production_count::SqlValue::Text(ACCOUNT_A));
    assert(a_fifo_owned && a_standard_owned);
    assert(b_fifo_owned && b_unobserved_owned && b_unknown_owned);
    assert(!cross_account);

    let a_first = production_count::counted_row_step(0i64,
        production_count::SqlValue::Integer(1i64));
    let a_second = match a_first {
        Ok(count) => production_count::counted_row_step(count,
            production_count::SqlValue::Integer(1i64)),
        Err(()) => Err(()),
    };
    let b_first = production_count::counted_row_step(0i64,
        production_count::SqlValue::Integer(1i64));
    let b_second = match b_first {
        Ok(count) => production_count::counted_row_step(count,
            production_count::SqlValue::Integer(1i64)),
        Err(()) => Err(()),
    };
    let b_third = match b_second {
        Ok(count) => production_count::counted_row_step(count,
            production_count::SqlValue::Integer(1i64)),
        Err(()) => Err(()),
    };
    assert(a_first == Ok(1i64) && a_second == Ok(2i64));
    assert(b_first == Ok(1i64) && b_second == Ok(2i64) && b_third == Ok(3i64));
}

fn topic_region_counts_are_exact_and_scope_owned() {
    let a_fifo = fixture_row(ACCOUNT_A, EAST, ARN_A_FIFO, Some("fifo"),
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::Truncated));
    let a_standard = fixture_row(ACCOUNT_A, EAST, ARN_A_STANDARD, Some("standard"),
        production_query_core::CapturedDetail::Complete);
    let b_fifo = fixture_row(ACCOUNT_B, WEST, ARN_B_FIFO, Some("fifo"),
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::DecodeFailed));
    let b_unobserved = fixture_row(ACCOUNT_B, WEST, ARN_B_UNOBSERVED, None,
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::NotCaptured));
    let b_unknown = fixture_row(ACCOUNT_B, WEST, ARN_B_UNKNOWN, None,
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::Truncated));

    let east_fifo = production_count::group_key_component_equal(
        production_count::SqlValue::Text(a_fifo.region),
        production_count::SqlValue::Text(EAST));
    let east_standard = production_count::group_key_component_equal(
        production_count::SqlValue::Text(a_standard.region),
        production_count::SqlValue::Text(EAST));
    let west_fifo = production_count::group_key_component_equal(
        production_count::SqlValue::Text(b_fifo.region),
        production_count::SqlValue::Text(WEST));
    let west_unobserved = production_count::group_key_component_equal(
        production_count::SqlValue::Text(b_unobserved.region),
        production_count::SqlValue::Text(WEST));
    let west_unknown = production_count::group_key_component_equal(
        production_count::SqlValue::Text(b_unknown.region),
        production_count::SqlValue::Text(WEST));
    let cross_region = production_count::group_key_component_equal(
        production_count::SqlValue::Text(b_fifo.region),
        production_count::SqlValue::Text(EAST));
    assert(east_fifo && east_standard);
    assert(west_fifo && west_unobserved && west_unknown);
    assert(!cross_region);

    let east_first = production_count::counted_row_step(0i64,
        production_count::SqlValue::Integer(1i64));
    let east_second = match east_first {
        Ok(count) => production_count::counted_row_step(count,
            production_count::SqlValue::Integer(1i64)),
        Err(()) => Err(()),
    };
    let west_first = production_count::counted_row_step(0i64,
        production_count::SqlValue::Integer(1i64));
    let west_second = match west_first {
        Ok(count) => production_count::counted_row_step(count,
            production_count::SqlValue::Integer(1i64)),
        Err(()) => Err(()),
    };
    let west_third = match west_second {
        Ok(count) => production_count::counted_row_step(count,
            production_count::SqlValue::Integer(1i64)),
        Err(()) => Err(()),
    };
    assert(east_first == Ok(1i64) && east_second == Ok(2i64));
    assert(west_first == Ok(1i64) && west_second == Ok(2i64) && west_third == Ok(3i64));
}

fn topic_state_groups_are_exact_and_unobserved_rows_are_excluded() {
    let a_fifo = fixture_row(ACCOUNT_A, EAST, ARN_A_FIFO, Some("fifo"),
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::Truncated));
    let a_standard = fixture_row(ACCOUNT_A, EAST, ARN_A_STANDARD, Some("standard"),
        production_query_core::CapturedDetail::Complete);
    let b_fifo = fixture_row(ACCOUNT_B, WEST, ARN_B_FIFO, Some("fifo"),
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::DecodeFailed));
    let b_unobserved = fixture_row(ACCOUNT_B, WEST, ARN_B_UNOBSERVED, None,
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::NotCaptured));
    let b_unknown = fixture_row(ACCOUNT_B, WEST, ARN_B_UNKNOWN, None,
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::Truncated));

    assert(a_fifo.state_observed && a_standard.state_observed && b_fifo.state_observed);
    assert(!b_unobserved.state_observed && !b_unknown.state_observed);
    assert(production_query_core::optional_text_matches(a_fifo.state, Some("fifo")));
    assert(production_query_core::optional_text_matches(a_standard.state, Some("standard")));
    assert(production_query_core::optional_text_matches(b_fifo.state, Some("fifo")));
    assert(production_query_core::optional_text_matches(b_unobserved.state, None));
    assert(production_query_core::optional_text_matches(b_unknown.state, None));
    assert(a_fifo.account_id@ == ACCOUNT_A@ && a_fifo.region@ == EAST@);
    assert(a_standard.account_id@ == ACCOUNT_A@ && a_standard.region@ == EAST@);
    assert(b_fifo.account_id@ == ACCOUNT_B@ && b_fifo.region@ == WEST@);

    let observed_equality = production_count::sql_typed_equality(
        production_count::SqlValue::Boolean(a_fifo.state_observed),
        production_count::SqlValue::Boolean(true));
    let observed_admitted = match observed_equality {
        production_count::SqlEquality::Equal => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(true)),
        production_count::SqlEquality::NotEqual => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(false)),
        production_count::SqlEquality::Null => production_count::filter_row_admission(
            production_count::SqlValue::Null),
        production_count::SqlEquality::TypeMismatch => Err(()),
    };
    let unobserved_equality = production_count::sql_typed_equality(
        production_count::SqlValue::Boolean(b_unobserved.state_observed),
        production_count::SqlValue::Boolean(true));
    let unobserved_admitted = match unobserved_equality {
        production_count::SqlEquality::Equal => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(true)),
        production_count::SqlEquality::NotEqual => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(false)),
        production_count::SqlEquality::Null => production_count::filter_row_admission(
            production_count::SqlValue::Null),
        production_count::SqlEquality::TypeMismatch => Err(()),
    };
    let unknown_equality = production_count::sql_typed_equality(
        production_count::SqlValue::Boolean(b_unknown.state_observed),
        production_count::SqlValue::Boolean(true));
    let unknown_admitted = match unknown_equality {
        production_count::SqlEquality::Equal => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(true)),
        production_count::SqlEquality::NotEqual => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(false)),
        production_count::SqlEquality::Null => production_count::filter_row_admission(
            production_count::SqlValue::Null),
        production_count::SqlEquality::TypeMismatch => Err(()),
    };
    assert(observed_admitted == Ok(true));
    assert(unobserved_admitted == Ok(false) && unknown_admitted == Ok(false));

    let a_fifo_state = match a_fifo.state {
        Some(value) => production_count::SqlValue::Text(value),
        None => production_count::SqlValue::Null,
    };
    let a_standard_state = match a_standard.state {
        Some(value) => production_count::SqlValue::Text(value),
        None => production_count::SqlValue::Null,
    };
    let b_fifo_state = match b_fifo.state {
        Some(value) => production_count::SqlValue::Text(value),
        None => production_count::SqlValue::Null,
    };
    let a_fifo_group = production_count::group_key_component_equal(a_fifo_state,
        production_count::SqlValue::Text("fifo"));
    let a_standard_group = production_count::group_key_component_equal(a_standard_state,
        production_count::SqlValue::Text("standard"));
    let b_fifo_group = production_count::group_key_component_equal(b_fifo_state,
        production_count::SqlValue::Text("fifo"));
    let cross_account_group = production_count::group_key_component_equal(
        production_count::SqlValue::Text(b_fifo.account_id),
        production_count::SqlValue::Text(ACCOUNT_A));
    assert(a_fifo_group && a_standard_group && b_fifo_group);
    assert(!cross_account_group);

    let a_fifo_count = production_count::counted_row_step(0i64,
        production_count::SqlValue::Integer(1i64));
    let a_standard_count = production_count::counted_row_step(0i64,
        production_count::SqlValue::Integer(1i64));
    let b_fifo_count = production_count::counted_row_step(0i64,
        production_count::SqlValue::Integer(1i64));
    assert(a_fifo_count == Ok(1i64));
    assert(a_standard_count == Ok(1i64) && b_fifo_count == Ok(1i64));
}

fn topic_missing_details_are_the_exact_ordered_fixture_rows() {
    let a_fifo = fixture_row(ACCOUNT_A, EAST, ARN_A_FIFO, Some("fifo"),
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::Truncated));
    let a_standard = fixture_row(ACCOUNT_A, EAST, ARN_A_STANDARD, Some("standard"),
        production_query_core::CapturedDetail::Complete);
    let b_unobserved = fixture_row(ACCOUNT_B, WEST, ARN_B_UNOBSERVED, None,
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::NotCaptured));
    let b_fifo = fixture_row(ACCOUNT_B, WEST, ARN_B_FIFO, Some("fifo"),
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::DecodeFailed));
    let b_unknown = fixture_row(ACCOUNT_B, WEST, ARN_B_UNKNOWN, None,
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::Truncated));

    assert(a_standard.details_complete);
    assert(production_query_core::optional_text_matches(
        a_standard.detail_missing_reason, None));
    assert(!a_fifo.details_complete && !b_unobserved.details_complete
        && !b_fifo.details_complete && !b_unknown.details_complete);
    assert(production_query_core::optional_text_matches(
        a_fifo.detail_missing_reason, Some("truncated")));
    assert(production_query_core::optional_text_matches(
        b_unobserved.detail_missing_reason, Some("not_captured")));
    assert(production_query_core::optional_text_matches(
        b_fifo.detail_missing_reason, Some("decode_failed")));
    assert(production_query_core::optional_text_matches(
        b_unknown.detail_missing_reason, Some("truncated")));
    assert(a_fifo.resource_id@ == ARN_A_FIFO@
        && b_unobserved.resource_id@ == ARN_B_UNOBSERVED@
        && b_fifo.resource_id@ == ARN_B_FIFO@
        && b_unknown.resource_id@ == ARN_B_UNKNOWN@);
    assert(a_fifo.account_id@ == ACCOUNT_A@ && a_fifo.region@ == EAST@);
    assert(b_unobserved.account_id@ == ACCOUNT_B@ && b_unobserved.region@ == WEST@);
    assert(b_fifo.account_id@ == ACCOUNT_B@ && b_fifo.region@ == WEST@);
    assert(b_unknown.account_id@ == ACCOUNT_B@ && b_unknown.region@ == WEST@);

    let complete_equality = production_count::sql_typed_equality(
        production_count::SqlValue::Boolean(a_standard.details_complete),
        production_count::SqlValue::Boolean(false));
    let complete_admitted = match complete_equality {
        production_count::SqlEquality::Equal => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(true)),
        production_count::SqlEquality::NotEqual => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(false)),
        production_count::SqlEquality::Null => production_count::filter_row_admission(
            production_count::SqlValue::Null),
        production_count::SqlEquality::TypeMismatch => Err(()),
    };
    let truncated_equality = production_count::sql_typed_equality(
        production_count::SqlValue::Boolean(a_fifo.details_complete),
        production_count::SqlValue::Boolean(false));
    let truncated_admitted = match truncated_equality {
        production_count::SqlEquality::Equal => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(true)),
        production_count::SqlEquality::NotEqual => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(false)),
        production_count::SqlEquality::Null => production_count::filter_row_admission(
            production_count::SqlValue::Null),
        production_count::SqlEquality::TypeMismatch => Err(()),
    };
    let not_captured_equality = production_count::sql_typed_equality(
        production_count::SqlValue::Boolean(b_unobserved.details_complete),
        production_count::SqlValue::Boolean(false));
    let not_captured_admitted = match not_captured_equality {
        production_count::SqlEquality::Equal => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(true)),
        production_count::SqlEquality::NotEqual => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(false)),
        production_count::SqlEquality::Null => production_count::filter_row_admission(
            production_count::SqlValue::Null),
        production_count::SqlEquality::TypeMismatch => Err(()),
    };
    let decode_failed_equality = production_count::sql_typed_equality(
        production_count::SqlValue::Boolean(b_fifo.details_complete),
        production_count::SqlValue::Boolean(false));
    let decode_failed_admitted = match decode_failed_equality {
        production_count::SqlEquality::Equal => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(true)),
        production_count::SqlEquality::NotEqual => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(false)),
        production_count::SqlEquality::Null => production_count::filter_row_admission(
            production_count::SqlValue::Null),
        production_count::SqlEquality::TypeMismatch => Err(()),
    };
    let unknown_equality = production_count::sql_typed_equality(
        production_count::SqlValue::Boolean(b_unknown.details_complete),
        production_count::SqlValue::Boolean(false));
    let unknown_admitted = match unknown_equality {
        production_count::SqlEquality::Equal => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(true)),
        production_count::SqlEquality::NotEqual => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(false)),
        production_count::SqlEquality::Null => production_count::filter_row_admission(
            production_count::SqlValue::Null),
        production_count::SqlEquality::TypeMismatch => Err(()),
    };
    assert(complete_admitted == Ok(false));
    assert(truncated_admitted == Ok(true) && not_captured_admitted == Ok(true));
    assert(decode_failed_admitted == Ok(true) && unknown_admitted == Ok(true));
}

fn repeated_topic_identity_is_deterministic_and_conflicts_reject() {
    let fresh = production_query_core::classify_identity_repeat(false, false);
    let fresh_with_payload = production_query_core::classify_identity_repeat(false, true);
    let first_duplicate = production_query_core::classify_identity_repeat(true, true);
    let second_duplicate = production_query_core::classify_identity_repeat(true, true);
    let conflict = production_query_core::classify_identity_repeat(true, false);
    let owned_scope = production_query_core::require_scope_index(Some(1usize));
    assert(fresh == production_query_core::IdentityRepeat::New);
    assert(fresh_with_payload == production_query_core::IdentityRepeat::New);
    assert(first_duplicate == production_query_core::IdentityRepeat::Duplicate);
    assert(second_duplicate == first_duplicate);
    assert(conflict == production_query_core::IdentityRepeat::Conflict);
    assert(owned_scope == Ok(1usize));
}

fn removed_topic_scope_rejects_then_recovers_without_stale_rows() {
    let kind = [65u8, 87, 83, 58, 58, 83, 78, 83, 58, 58, 84, 111, 112, 105, 99];
    let account_a = [49u8; 12];
    let account_b = [50u8; 12];
    let east = [117u8, 115, 45, 101, 97, 115, 116, 45, 49];
    let west = [117u8, 115, 45, 119, 101, 115, 116, 45, 50];
    let scope_a = production_query_core::new_coverage_scope(
        kind.as_slice(), account_a.as_slice(), east.as_slice());
    let scope_b = production_query_core::new_coverage_scope(
        kind.as_slice(), account_b.as_slice(), west.as_slice());
    let a_matches = production_query_core::coverage_scope_matches_bytes(
        scope_a, kind.as_slice(), None, None);
    let b_matches = production_query_core::coverage_scope_matches_bytes(
        scope_b, kind.as_slice(), None, None);
    let cross_account = production_query_core::coverage_scope_matches_bytes(
        scope_a, kind.as_slice(), Some(account_b.as_slice()), Some(west.as_slice()));

    let valid_a = production_query_core::coverage_scope_step(false, true, a_matches, true);
    let valid_b = production_query_core::coverage_scope_step(
        valid_a.0, valid_a.1, b_matches, true);
    let valid = production_query_core::coverage_scope_result(valid_b.0, valid_b.1);
    assert(valid && a_matches && b_matches && !cross_account);

    let missing_scope = production_query_core::require_scope_index(None);
    let missing_rejected = match missing_scope {
        Err(production_query_core::ScopeLookupError::MissingScope) => true,
        Ok(_) => false,
    };
    assert(missing_rejected);

    // A new rejected invocation starts from the initial fold, not valid_b.
    let rejected_a = production_query_core::coverage_scope_step(false, true, a_matches, false);
    let rejected_b = production_query_core::coverage_scope_step(
        rejected_a.0, rejected_a.1, b_matches, true);
    let rejected = production_query_core::coverage_scope_result(rejected_b.0, rejected_b.1);
    let row = fixture_row(ACCOUNT_A, EAST, ARN_A_FIFO, Some("fifo"),
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::Truncated));
    let suppressed = production_query_core::published_row(rejected, Some(row));
    let suppressed_is_none = suppressed.is_none();
    assert(!rejected && suppressed_is_none);

    // Recovery is also a fresh fold and publishes only after complete coverage.
    let recovered_a = production_query_core::coverage_scope_step(false, true, a_matches, true);
    let recovered_b = production_query_core::coverage_scope_step(
        recovered_a.0, recovered_a.1, b_matches, true);
    let recovered = production_query_core::coverage_scope_result(recovered_b.0, recovered_b.1);
    let published = production_query_core::published_row(recovered, Some(row));
    let published_is_some = published.is_some();
    assert(recovered && published_is_some);
}

fn main() {
}

} // verus!
