#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/query/q03/decision.rs"]
mod production_count;
#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod production_query_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

const ACCOUNT_A: &'static str = "111111111111";

const ACCOUNT_B: &'static str = "222222222222";

const EAST: &'static str = "us-east-1";

const WEST: &'static str = "us-west-2";

const KIND: &'static str = "AWS::EC2::Subnet";

// This is only a fixture constructor: every projected field comes from the
// production row helper, including detail and absent-state handling.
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
    let complete = production_query_core::project_detail(detail).complete;
    let projected_state = production_query_core::project_text_state(state, complete, true);
    production_query_core::project_inventory_row(
        account_id,
        region,
        KIND,
        resource_id,
        projected_state,
        detail,
    )
}

fn identifiers_are_the_four_native_subnet_rows() {
    let a1 = fixture_row(
        ACCOUNT_A,
        EAST,
        "subnet-a1",
        Some("available"),
        production_query_core::CapturedDetail::Complete,
    );
    let a2 = fixture_row(
        ACCOUNT_A,
        EAST,
        "subnet-a2",
        Some("pending"),
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::Truncated,
        ),
    );
    let b1 = fixture_row(
        ACCOUNT_B,
        WEST,
        "subnet-b1",
        None,
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::DecodeFailed,
        ),
    );
    let b2 = fixture_row(
        ACCOUNT_B,
        WEST,
        "subnet-b2",
        None,
        production_query_core::CapturedDetail::Complete,
    );

    let a1_kind = production_count::sql_typed_equality(
        production_count::SqlValue::Text(a1.kind),
        production_count::SqlValue::Text(KIND),
    );
    let a2_kind = production_count::sql_typed_equality(
        production_count::SqlValue::Text(a2.kind),
        production_count::SqlValue::Text(KIND),
    );
    let b1_kind = production_count::sql_typed_equality(
        production_count::SqlValue::Text(b1.kind),
        production_count::SqlValue::Text(KIND),
    );
    let b2_kind = production_count::sql_typed_equality(
        production_count::SqlValue::Text(b2.kind),
        production_count::SqlValue::Text(KIND),
    );
    let a1_admitted = match a1_kind {
        production_count::SqlEquality::Equal => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(true),
        ),
        production_count::SqlEquality::NotEqual => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(false),
        ),
        production_count::SqlEquality::Null => production_count::filter_row_admission(
            production_count::SqlValue::Null,
        ),
        production_count::SqlEquality::TypeMismatch => Err(()),
    };
    let a2_admitted = match a2_kind {
        production_count::SqlEquality::Equal => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(true),
        ),
        production_count::SqlEquality::NotEqual => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(false),
        ),
        production_count::SqlEquality::Null => production_count::filter_row_admission(
            production_count::SqlValue::Null,
        ),
        production_count::SqlEquality::TypeMismatch => Err(()),
    };
    let b1_admitted = match b1_kind {
        production_count::SqlEquality::Equal => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(true),
        ),
        production_count::SqlEquality::NotEqual => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(false),
        ),
        production_count::SqlEquality::Null => production_count::filter_row_admission(
            production_count::SqlValue::Null,
        ),
        production_count::SqlEquality::TypeMismatch => Err(()),
    };
    let b2_admitted = match b2_kind {
        production_count::SqlEquality::Equal => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(true),
        ),
        production_count::SqlEquality::NotEqual => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(false),
        ),
        production_count::SqlEquality::Null => production_count::filter_row_admission(
            production_count::SqlValue::Null,
        ),
        production_count::SqlEquality::TypeMismatch => Err(()),
    };

    assert(a1_admitted == Ok(true));
    assert(a2_admitted == Ok(true));
    assert(b1_admitted == Ok(true));
    assert(b2_admitted == Ok(true));
    assert(a1.account_id@ == ACCOUNT_A@ && a1.region@ == EAST@);
    assert(a1.resource_id@ == "subnet-a1"@);
    assert(a2.account_id@ == ACCOUNT_A@ && a2.region@ == EAST@);
    assert(a2.resource_id@ == "subnet-a2"@);
    assert(b1.account_id@ == ACCOUNT_B@ && b1.region@ == WEST@);
    assert(b1.resource_id@ == "subnet-b1"@);
    assert(b2.account_id@ == ACCOUNT_B@ && b2.region@ == WEST@);
    assert(b2.resource_id@ == "subnet-b2"@);
}

fn count_by_account_is_two_and_two() {
    let a1 = fixture_row(
        ACCOUNT_A,
        EAST,
        "subnet-a1",
        Some("available"),
        production_query_core::CapturedDetail::Complete,
    );
    let a2 = fixture_row(
        ACCOUNT_A,
        EAST,
        "subnet-a2",
        Some("pending"),
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::Truncated,
        ),
    );
    let b1 = fixture_row(
        ACCOUNT_B,
        WEST,
        "subnet-b1",
        None,
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::DecodeFailed,
        ),
    );
    let b2 = fixture_row(
        ACCOUNT_B,
        WEST,
        "subnet-b2",
        None,
        production_query_core::CapturedDetail::Complete,
    );
    let account_a = production_count::SqlValue::Text(ACCOUNT_A);
    let account_b = production_count::SqlValue::Text(ACCOUNT_B);
    let a1_account = production_count::SqlValue::Text(a1.account_id);
    let a2_account = production_count::SqlValue::Text(a2.account_id);
    let b1_account = production_count::SqlValue::Text(b1.account_id);
    let b2_account = production_count::SqlValue::Text(b2.account_id);
    let (a1_a, a2_a, b1_a, b2_a) = (
        production_count::group_key_component_equal(a1_account, account_a),
        production_count::group_key_component_equal(a2_account, account_a),
        production_count::group_key_component_equal(b1_account, account_a),
        production_count::group_key_component_equal(b2_account, account_a),
    );
    assert(a1_a && a2_a && !b1_a && !b2_a);
    let (a1_b, a2_b, b1_b, b2_b) = (
        production_count::group_key_component_equal(a1_account, account_b),
        production_count::group_key_component_equal(a2_account, account_b),
        production_count::group_key_component_equal(b1_account, account_b),
        production_count::group_key_component_equal(b2_account, account_b),
    );
    assert(!a1_b && !a2_b && b1_b && b2_b);

    let a_first = production_count::counted_row_step(0i64, production_count::SqlValue::Integer(1));
    let a_second = match a_first {
        Ok(count) => production_count::counted_row_step(
            count,
            production_count::SqlValue::Integer(1),
        ),
        Err(()) => Err(()),
    };
    let b_first = production_count::counted_row_step(0i64, production_count::SqlValue::Integer(1));
    let b_second = match b_first {
        Ok(count) => production_count::counted_row_step(
            count,
            production_count::SqlValue::Integer(1),
        ),
        Err(()) => Err(()),
    };
    assert(a_second == Ok(2i64));
    assert(b_second == Ok(2i64));
}

fn count_by_region_is_two_and_two() {
    let a1 = fixture_row(
        ACCOUNT_A,
        EAST,
        "subnet-a1",
        Some("available"),
        production_query_core::CapturedDetail::Complete,
    );
    let a2 = fixture_row(
        ACCOUNT_A,
        EAST,
        "subnet-a2",
        Some("pending"),
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::Truncated,
        ),
    );
    let b1 = fixture_row(
        ACCOUNT_B,
        WEST,
        "subnet-b1",
        None,
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::DecodeFailed,
        ),
    );
    let b2 = fixture_row(
        ACCOUNT_B,
        WEST,
        "subnet-b2",
        None,
        production_query_core::CapturedDetail::Complete,
    );
    let region_east = production_count::SqlValue::Text(EAST);
    let region_west = production_count::SqlValue::Text(WEST);
    let a1_region = production_count::SqlValue::Text(a1.region);
    let a2_region = production_count::SqlValue::Text(a2.region);
    let b1_region = production_count::SqlValue::Text(b1.region);
    let b2_region = production_count::SqlValue::Text(b2.region);
    let (a1_east, a2_east, b1_east, b2_east) = (
        production_count::group_key_component_equal(a1_region, region_east),
        production_count::group_key_component_equal(a2_region, region_east),
        production_count::group_key_component_equal(b1_region, region_east),
        production_count::group_key_component_equal(b2_region, region_east),
    );
    assert(a1_east && a2_east && !b1_east && !b2_east);
    let (a1_west, a2_west, b1_west, b2_west) = (
        production_count::group_key_component_equal(a1_region, region_west),
        production_count::group_key_component_equal(a2_region, region_west),
        production_count::group_key_component_equal(b1_region, region_west),
        production_count::group_key_component_equal(b2_region, region_west),
    );
    assert(!a1_west && !a2_west && b1_west && b2_west);

    let east_first = production_count::counted_row_step(
        0i64,
        production_count::SqlValue::Integer(1),
    );
    let east_second = match east_first {
        Ok(count) => production_count::counted_row_step(
            count,
            production_count::SqlValue::Integer(1),
        ),
        Err(()) => Err(()),
    };
    let west_first = production_count::counted_row_step(
        0i64,
        production_count::SqlValue::Integer(1),
    );
    let west_second = match west_first {
        Ok(count) => production_count::counted_row_step(
            count,
            production_count::SqlValue::Integer(1),
        ),
        Err(()) => Err(()),
    };
    assert(east_second == Ok(2i64));
    assert(west_second == Ok(2i64));
}

fn state_groups_keep_observed_null_separate_from_missing_detail() {
    let a1 = fixture_row(
        ACCOUNT_A,
        EAST,
        "subnet-a1",
        Some("available"),
        production_query_core::CapturedDetail::Complete,
    );
    let a2 = fixture_row(
        ACCOUNT_A,
        EAST,
        "subnet-a2",
        Some("pending"),
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::Truncated,
        ),
    );
    let b1 = fixture_row(
        ACCOUNT_B,
        WEST,
        "subnet-b1",
        None,
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::DecodeFailed,
        ),
    );
    let b2 = fixture_row(
        ACCOUNT_B,
        WEST,
        "subnet-b2",
        None,
        production_query_core::CapturedDetail::Complete,
    );
    let a1_state = match a1.state {
        Some(value) => production_count::SqlValue::Text(value),
        None => production_count::SqlValue::Null,
    };
    let a2_state = match a2.state {
        Some(value) => production_count::SqlValue::Text(value),
        None => production_count::SqlValue::Null,
    };
    let b1_state = match b1.state {
        Some(value) => production_count::SqlValue::Text(value),
        None => production_count::SqlValue::Null,
    };
    let b2_state = match b2.state {
        Some(value) => production_count::SqlValue::Text(value),
        None => production_count::SqlValue::Null,
    };
    let a1_observed = production_count::sql_typed_equality(
        production_count::SqlValue::Boolean(a1.state_observed),
        production_count::SqlValue::Boolean(true),
    );
    let a2_observed = production_count::sql_typed_equality(
        production_count::SqlValue::Boolean(a2.state_observed),
        production_count::SqlValue::Boolean(true),
    );
    let b1_observed = production_count::sql_typed_equality(
        production_count::SqlValue::Boolean(b1.state_observed),
        production_count::SqlValue::Boolean(true),
    );
    let b2_observed = production_count::sql_typed_equality(
        production_count::SqlValue::Boolean(b2.state_observed),
        production_count::SqlValue::Boolean(true),
    );
    let a1_admitted = match a1_observed {
        production_count::SqlEquality::Equal => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(true),
        ),
        production_count::SqlEquality::NotEqual => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(false),
        ),
        production_count::SqlEquality::Null => production_count::filter_row_admission(
            production_count::SqlValue::Null,
        ),
        production_count::SqlEquality::TypeMismatch => Err(()),
    };
    let a2_admitted = match a2_observed {
        production_count::SqlEquality::Equal => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(true),
        ),
        production_count::SqlEquality::NotEqual => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(false),
        ),
        production_count::SqlEquality::Null => production_count::filter_row_admission(
            production_count::SqlValue::Null,
        ),
        production_count::SqlEquality::TypeMismatch => Err(()),
    };
    let b1_admitted = match b1_observed {
        production_count::SqlEquality::Equal => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(true),
        ),
        production_count::SqlEquality::NotEqual => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(false),
        ),
        production_count::SqlEquality::Null => production_count::filter_row_admission(
            production_count::SqlValue::Null,
        ),
        production_count::SqlEquality::TypeMismatch => Err(()),
    };
    let b2_admitted = match b2_observed {
        production_count::SqlEquality::Equal => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(true),
        ),
        production_count::SqlEquality::NotEqual => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(false),
        ),
        production_count::SqlEquality::Null => production_count::filter_row_admission(
            production_count::SqlValue::Null,
        ),
        production_count::SqlEquality::TypeMismatch => Err(()),
    };

    assert(a1_admitted == Ok(true));
    assert(a2_admitted == Ok(true));
    assert(b1_admitted == Ok(false));
    assert(b2_admitted == Ok(true));
    let b1_state_is_none = b1.state.is_none();
    let b2_state_is_none = b2.state.is_none();
    assert(b1_state_is_none && !b1.state_observed);
    assert(b2_state_is_none && b2.state_observed);
    let available = production_count::SqlValue::Text("available");
    let pending = production_count::SqlValue::Text("pending");
    let null_state = production_count::SqlValue::Null;
    let (a1_available, a2_available, b1_available, b2_available) = (
        production_count::group_key_component_equal(a1_state, available),
        production_count::group_key_component_equal(a2_state, available),
        production_count::group_key_component_equal(b1_state, available),
        production_count::group_key_component_equal(b2_state, available),
    );
    assert(a1_available && !a2_available && !b1_available && !b2_available);
    let (a1_pending, a2_pending, b1_pending, b2_pending) = (
        production_count::group_key_component_equal(a1_state, pending),
        production_count::group_key_component_equal(a2_state, pending),
        production_count::group_key_component_equal(b1_state, pending),
        production_count::group_key_component_equal(b2_state, pending),
    );
    assert(!a1_pending && a2_pending && !b1_pending && !b2_pending);
    let (a1_null, a2_null, b1_null, b2_null) = (
        production_count::group_key_component_equal(a1_state, null_state),
        production_count::group_key_component_equal(a2_state, null_state),
        production_count::group_key_component_equal(b1_state, null_state),
        production_count::group_key_component_equal(b2_state, null_state),
    );
    assert(!a1_null && !a2_null && b1_null && b2_null);
}

fn state_group_counts_are_one_one_and_one() {
    let a1 = fixture_row(
        ACCOUNT_A,
        EAST,
        "subnet-a1",
        Some("available"),
        production_query_core::CapturedDetail::Complete,
    );
    let a2 = fixture_row(
        ACCOUNT_A,
        EAST,
        "subnet-a2",
        Some("pending"),
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::Truncated,
        ),
    );
    let b1 = fixture_row(
        ACCOUNT_B,
        WEST,
        "subnet-b1",
        None,
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::DecodeFailed,
        ),
    );
    let b2 = fixture_row(
        ACCOUNT_B,
        WEST,
        "subnet-b2",
        None,
        production_query_core::CapturedDetail::Complete,
    );
    let a1_state = match a1.state {
        Some(value) => production_count::SqlValue::Text(value),
        None => production_count::SqlValue::Null,
    };
    let a2_state = match a2.state {
        Some(value) => production_count::SqlValue::Text(value),
        None => production_count::SqlValue::Null,
    };
    let b1_state = match b1.state {
        Some(value) => production_count::SqlValue::Text(value),
        None => production_count::SqlValue::Null,
    };
    let b2_state = match b2.state {
        Some(value) => production_count::SqlValue::Text(value),
        None => production_count::SqlValue::Null,
    };
    let available = production_count::SqlValue::Text("available");
    let pending = production_count::SqlValue::Text("pending");
    let null_state = production_count::SqlValue::Null;
    let (a1_available, a2_available, b1_available, b2_available) = (
        production_count::group_key_component_equal(a1_state, available),
        production_count::group_key_component_equal(a2_state, available),
        production_count::group_key_component_equal(b1_state, available),
        production_count::group_key_component_equal(b2_state, available),
    );
    assert(a1_available && !a2_available && !b1_available && !b2_available);
    let (a1_pending, a2_pending, b1_pending, b2_pending) = (
        production_count::group_key_component_equal(a1_state, pending),
        production_count::group_key_component_equal(a2_state, pending),
        production_count::group_key_component_equal(b1_state, pending),
        production_count::group_key_component_equal(b2_state, pending),
    );
    assert(!a1_pending && a2_pending && !b1_pending && !b2_pending);
    let (a1_null, a2_null, b1_null, b2_null) = (
        production_count::group_key_component_equal(a1_state, null_state),
        production_count::group_key_component_equal(a2_state, null_state),
        production_count::group_key_component_equal(b1_state, null_state),
        production_count::group_key_component_equal(b2_state, null_state),
    );
    assert(!a1_null && !a2_null && b1_null && b2_null);
    let a1_admitted = production_count::filter_row_admission(
        production_count::SqlValue::Boolean(a1.state_observed),
    );
    let a2_admitted = production_count::filter_row_admission(
        production_count::SqlValue::Boolean(a2.state_observed),
    );
    let b1_admitted = production_count::filter_row_admission(
        production_count::SqlValue::Boolean(b1.state_observed),
    );
    let b2_admitted = production_count::filter_row_admission(
        production_count::SqlValue::Boolean(b2.state_observed),
    );
    assert(a1_admitted == Ok(true));
    assert(a2_admitted == Ok(true));
    assert(b1_admitted == Ok(false));
    assert(b2_admitted == Ok(true));

    let available_count = production_count::counted_row_step(
        0i64,
        production_count::SqlValue::Integer(1),
    );
    let pending_count = production_count::counted_row_step(
        0i64,
        production_count::SqlValue::Integer(1),
    );
    let null_count = production_count::counted_row_step(
        0i64,
        production_count::SqlValue::Integer(1),
    );
    assert(available_count == Ok(1i64));
    assert(pending_count == Ok(1i64));
    assert(null_count == Ok(1i64));
}

fn missing_details_are_exactly_truncated_and_decode_failed() {
    let a1 = fixture_row(
        ACCOUNT_A,
        EAST,
        "subnet-a1",
        Some("available"),
        production_query_core::CapturedDetail::Complete,
    );
    let a2 = fixture_row(
        ACCOUNT_A,
        EAST,
        "subnet-a2",
        Some("pending"),
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::Truncated,
        ),
    );
    let b1 = fixture_row(
        ACCOUNT_B,
        WEST,
        "subnet-b1",
        None,
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::DecodeFailed,
        ),
    );
    let b2 = fixture_row(
        ACCOUNT_B,
        WEST,
        "subnet-b2",
        None,
        production_query_core::CapturedDetail::Complete,
    );
    let a1_missing = production_count::sql_typed_equality(
        production_count::SqlValue::Boolean(a1.details_complete),
        production_count::SqlValue::Boolean(false),
    );
    let a2_missing = production_count::sql_typed_equality(
        production_count::SqlValue::Boolean(a2.details_complete),
        production_count::SqlValue::Boolean(false),
    );
    let b1_missing = production_count::sql_typed_equality(
        production_count::SqlValue::Boolean(b1.details_complete),
        production_count::SqlValue::Boolean(false),
    );
    let b2_missing = production_count::sql_typed_equality(
        production_count::SqlValue::Boolean(b2.details_complete),
        production_count::SqlValue::Boolean(false),
    );
    let a1_admitted = match a1_missing {
        production_count::SqlEquality::Equal => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(true),
        ),
        production_count::SqlEquality::NotEqual => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(false),
        ),
        production_count::SqlEquality::Null => production_count::filter_row_admission(
            production_count::SqlValue::Null,
        ),
        production_count::SqlEquality::TypeMismatch => Err(()),
    };
    let a2_admitted = match a2_missing {
        production_count::SqlEquality::Equal => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(true),
        ),
        production_count::SqlEquality::NotEqual => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(false),
        ),
        production_count::SqlEquality::Null => production_count::filter_row_admission(
            production_count::SqlValue::Null,
        ),
        production_count::SqlEquality::TypeMismatch => Err(()),
    };
    let b1_admitted = match b1_missing {
        production_count::SqlEquality::Equal => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(true),
        ),
        production_count::SqlEquality::NotEqual => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(false),
        ),
        production_count::SqlEquality::Null => production_count::filter_row_admission(
            production_count::SqlValue::Null,
        ),
        production_count::SqlEquality::TypeMismatch => Err(()),
    };
    let b2_admitted = match b2_missing {
        production_count::SqlEquality::Equal => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(true),
        ),
        production_count::SqlEquality::NotEqual => production_count::filter_row_admission(
            production_count::SqlValue::Boolean(false),
        ),
        production_count::SqlEquality::Null => production_count::filter_row_admission(
            production_count::SqlValue::Null,
        ),
        production_count::SqlEquality::TypeMismatch => Err(()),
    };

    assert(a1_admitted == Ok(false));
    assert(a2_admitted == Ok(true));
    assert(b1_admitted == Ok(true));
    assert(b2_admitted == Ok(false));
    assert(a1.details_complete && b2.details_complete);
    assert(!a2.details_complete && !b1.details_complete);
    assert(production_query_core::optional_text_matches(
        a2.detail_missing_reason,
        Some("truncated"),
    ));
    assert(production_query_core::optional_text_matches(
        b1.detail_missing_reason,
        Some("decode_failed"),
    ));
    assert(production_query_core::optional_text_matches(a1.detail_missing_reason, None));
    assert(production_query_core::optional_text_matches(b2.detail_missing_reason, None));
    assert(a2.resource_id@ == "subnet-a2"@);
    assert(b1.resource_id@ == "subnet-b1"@);
}

fn removed_account_scope_rejects_without_cross_account_recovery() {
    let kind = [65u8, 87, 83, 58, 58, 69, 67, 50, 58, 58, 83, 117, 98, 110, 101, 116];
    let account_a = [49u8;12];
    let account_b = [50u8;12];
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

    let missing_scope = production_query_core::require_scope_index(None);
    let present_scope = production_query_core::require_scope_index(Some(0usize));
    let missing_scope_rejected = match missing_scope {
        Err(production_query_core::ScopeLookupError::MissingScope) => true,
        Ok(_) => false,
    };
    assert(missing_scope_rejected);
    assert(present_scope == Ok(0usize));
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

fn unsafe_projection_publishes_no_row_and_safe_projection_publishes_the_fixture() {
    let row = fixture_row(
        ACCOUNT_A,
        EAST,
        "subnet-a1",
        Some("available"),
        production_query_core::CapturedDetail::Complete,
    );
    let suppressed = production_query_core::published_row(false, Some(row));
    let published = production_query_core::published_row(true, Some(row));
    let suppressed_is_none = suppressed.is_none();
    let published_is_some = published.is_some();
    let unsafe_projection = production_query_core::projection_is_safe(
        true,
        true,
        false,
        true,
        true,
    );
    let safe_projection = production_query_core::projection_is_safe(true, true, true, true, true);
    assert(suppressed_is_none);
    assert(published_is_some);
    assert(!unsafe_projection);
    assert(safe_projection);
}

fn main() {
}

} // verus!
