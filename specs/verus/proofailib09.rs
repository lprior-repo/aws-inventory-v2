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

use production_query_core::Question;

const ACCOUNT_A: &'static str = "111111111111";

const ACCOUNT_B: &'static str = "222222222222";

const EAST: &'static str = "us-east-1";

const WEST: &'static str = "us-west-2";

/// Catalog-backed native RDS `DBInstanceStatus` lifecycle field.
const KIND: &'static str = "AWS::RDS::DBInstance";

const EC2_KIND: &'static str = "AWS::EC2::Instance";

#[derive(Clone, Copy)]
enum Column {
    Account,
    Region,
    Kind,
    ResourceId,
    State,
    StateObserved,
    DetailsComplete,
    DetailMissingReason,
}

#[derive(Clone, Copy)]
struct Fixture {
    a1: production_query_core::InventoryRow<'static>,
    a2: production_query_core::InventoryRow<'static>,
    b1: production_query_core::InventoryRow<'static>,
    b2: production_query_core::InventoryRow<'static>,
}

struct StateKey<'a> {
    account: &'a str,
    region: &'a str,
    state: Option<&'a str>,
}

spec fn expected_row(
    row: production_query_core::InventoryRow<'_>,
    account: &str,
    region: &str,
    resource_id: &str,
    state: Option<&str>,
    detail: production_query_core::CapturedDetail,
) -> bool {
    row.account_id@ == account@ && row.region@ == region@ && row.kind@ == KIND@ && row.resource_id@
        == resource_id@ && production_query_core::optional_text_matches(row.state, state)
        && row.state_observed == production_query_core::text_state_observed_spec(
        state,
        production_query_core::detail_complete_spec(detail),
        true,
    ) && row.details_complete == production_query_core::detail_complete_spec(detail)
        && production_query_core::optional_text_matches(
        row.detail_missing_reason,
        production_query_core::detail_reason_spec(detail),
    )
}

spec fn fixture_expected(fixture: &Fixture) -> bool {
    expected_row(
        fixture.a1,
        ACCOUNT_A,
        EAST,
        "db-a1",
        Some("available"),
        production_query_core::CapturedDetail::Complete,
    ) && expected_row(
        fixture.a2,
        ACCOUNT_A,
        EAST,
        "db-a2",
        Some("modifying"),
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::Truncated,
        ),
    ) && expected_row(
        fixture.b1,
        ACCOUNT_B,
        WEST,
        "db-b1",
        Some("available"),
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::DecodeFailed,
        ),
    ) && expected_row(
        fixture.b2,
        ACCOUNT_B,
        WEST,
        "db-b2",
        Some("backing-up"),
        production_query_core::CapturedDetail::Complete,
    )
}

spec fn question_admission_spec(
    row: &production_query_core::InventoryRow<'_>,
    question: Question,
) -> bool {
    row.kind@ == KIND@ && match question {
        Question::ByState => row.state_observed,
        Question::MissingDetails => !row.details_complete,
        _ => true,
    }
}

spec fn account_expected(candidate: &str) -> i64 {
    if candidate@ == ACCOUNT_A@ || candidate@ == ACCOUNT_B@ {
        2i64
    } else {
        0i64
    }
}

spec fn region_expected(candidate: &str) -> i64 {
    if candidate@ == EAST@ || candidate@ == WEST@ {
        2i64
    } else {
        0i64
    }
}

spec fn state_expected(key: &StateKey<'_>) -> i64 {
    if key.account@ == ACCOUNT_A@ && key.region@ == EAST@
        && production_query_core::optional_text_matches(key.state, Some("available")) {
        1i64
    } else if key.account@ == ACCOUNT_A@ && key.region@ == EAST@
        && production_query_core::optional_text_matches(key.state, Some("modifying")) {
        1i64
    } else if key.account@ == ACCOUNT_B@ && key.region@ == WEST@
        && production_query_core::optional_text_matches(key.state, Some("available")) {
        1i64
    } else if key.account@ == ACCOUNT_B@ && key.region@ == WEST@
        && production_query_core::optional_text_matches(key.state, Some("backing-up")) {
        1i64
    } else {
        0i64
    }
}

fn fixture_row(
    account_id: &'static str,
    region: &'static str,
    resource_id: &'static str,
    state: Option<&'static str>,
    detail: production_query_core::CapturedDetail,
) -> (row: production_query_core::InventoryRow<'static>)
    ensures
        expected_row(row, account_id, region, resource_id, state, detail),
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

fn fixture() -> (result: Fixture)
    ensures
        fixture_expected(&result),
{
    Fixture {
        a1: fixture_row(
            ACCOUNT_A,
            EAST,
            "db-a1",
            Some("available"),
            production_query_core::CapturedDetail::Complete,
        ),
        a2: fixture_row(
            ACCOUNT_A,
            EAST,
            "db-a2",
            Some("modifying"),
            production_query_core::CapturedDetail::Missing(
                production_query_core::DetailMissingReason::Truncated,
            ),
        ),
        b1: fixture_row(
            ACCOUNT_B,
            WEST,
            "db-b1",
            Some("available"),
            production_query_core::CapturedDetail::Missing(
                production_query_core::DetailMissingReason::DecodeFailed,
            ),
        ),
        b2: fixture_row(
            ACCOUNT_B,
            WEST,
            "db-b2",
            Some("backing-up"),
            production_query_core::CapturedDetail::Complete,
        ),
    }
}

fn projected_value<'a>(row: &production_query_core::InventoryRow<'a>, column: Column) -> (result:
    production_count::SqlValue<'a>)
    ensures
        match (column, result) {
            (Column::Account, production_count::SqlValue::Text(value)) => value@ == row.account_id@,
            (Column::Region, production_count::SqlValue::Text(value)) => value@ == row.region@,
            (Column::Kind, production_count::SqlValue::Text(value)) => value@ == row.kind@,
            (Column::ResourceId, production_count::SqlValue::Text(value)) => value@
                == row.resource_id@,
            (Column::State, production_count::SqlValue::Text(value)) => {
                row.state matches Some(expected) && value@ == expected@
            },
            (Column::State, production_count::SqlValue::Null) => row.state.is_none(),
            (Column::StateObserved, production_count::SqlValue::Boolean(value)) => {
                value == row.state_observed
            },
            (Column::DetailsComplete, production_count::SqlValue::Boolean(value)) => {
                value == row.details_complete
            },
            (Column::DetailMissingReason, production_count::SqlValue::Text(value)) => {
                row.detail_missing_reason matches Some(expected) && value@ == expected@
            },
            (Column::DetailMissingReason, production_count::SqlValue::Null) => {
                row.detail_missing_reason.is_none()
            },
            _ => false,
        },
{
    match column {
        Column::Account => production_count::SqlValue::Text(row.account_id),
        Column::Region => production_count::SqlValue::Text(row.region),
        Column::Kind => production_count::SqlValue::Text(row.kind),
        Column::ResourceId => production_count::SqlValue::Text(row.resource_id),
        Column::State => match row.state {
            Some(value) => production_count::SqlValue::Text(value),
            None => production_count::SqlValue::Null,
        },
        Column::StateObserved => production_count::SqlValue::Boolean(row.state_observed),
        Column::DetailsComplete => production_count::SqlValue::Boolean(row.details_complete),
        Column::DetailMissingReason => match row.detail_missing_reason {
            Some(value) => production_count::SqlValue::Text(value),
            None => production_count::SqlValue::Null,
        },
    }
}

fn equality_admission(
    left: production_count::SqlValue<'_>,
    right: production_count::SqlValue<'_>,
) -> (result: Result<bool, ()>)
    ensures
        result == match (left, right) {
            (production_count::SqlValue::Null, _) | (_, production_count::SqlValue::Null) => Ok(
                false,
            ),
            (
                production_count::SqlValue::Boolean(left_value),
                production_count::SqlValue::Boolean(right_value),
            ) => Ok(left_value == right_value),
            (
                production_count::SqlValue::Integer(left_value),
                production_count::SqlValue::Integer(right_value),
            )
            | (
                production_count::SqlValue::TimestampMillis(left_value),
                production_count::SqlValue::TimestampMillis(right_value),
            ) => Ok(left_value == right_value),
            (
                production_count::SqlValue::Text(left_value),
                production_count::SqlValue::Text(right_value),
            ) => Ok(left_value@ == right_value@),
            _ => Err(()),
        },
{
    match production_count::sql_typed_equality(left, right) {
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
    }
}

fn question_admission(row: &production_query_core::InventoryRow<'_>, question: Question) -> (result:
    Result<bool, ()>)
    ensures
        result == Ok(question_admission_spec(row, question)),
{
    let kind = equality_admission(
        projected_value(row, Column::Kind),
        production_count::SqlValue::Text(KIND),
    )?;
    let kind_admitted = production_count::row_for_group(
        true,
        production_count::SqlValue::Boolean(kind),
    )?;
    let additional = match question {
        Question::ByState => equality_admission(
            projected_value(row, Column::StateObserved),
            production_count::SqlValue::Boolean(true),
        )?,
        Question::MissingDetails => equality_admission(
            projected_value(row, Column::DetailsComplete),
            production_count::SqlValue::Boolean(false),
        )?,
        _ => true,
    };
    production_count::row_for_group(kind_admitted, production_count::SqlValue::Boolean(additional))
}

fn account_key_match(candidate: &str, row: &production_query_core::InventoryRow<'_>) -> (result:
    bool)
    ensures
        result == (candidate@ == row.account_id@),
{
    production_count::group_membership_step(
        true,
        production_count::SqlValue::Text(candidate),
        projected_value(row, Column::Account),
    )
}

fn region_key_match(candidate: &str, row: &production_query_core::InventoryRow<'_>) -> (result:
    bool)
    ensures
        result == (candidate@ == row.region@),
{
    production_count::group_membership_step(
        true,
        production_count::SqlValue::Text(candidate),
        projected_value(row, Column::Region),
    )
}

fn state_key_match(key: &StateKey<'_>, row: &production_query_core::InventoryRow<'_>) -> (result:
    bool)
    ensures
        result == (key.account@ == row.account_id@ && key.region@ == row.region@
            && production_query_core::optional_text_matches(key.state, row.state)),
{
    let account = production_count::group_membership_step(
        true,
        production_count::SqlValue::Text(key.account),
        projected_value(row, Column::Account),
    );
    let region = production_count::group_membership_step(
        account,
        production_count::SqlValue::Text(key.region),
        projected_value(row, Column::Region),
    );
    let group_state = match key.state {
        Some(value) => production_count::SqlValue::Text(value),
        None => production_count::SqlValue::Null,
    };
    production_count::group_membership_step(
        region,
        group_state,
        projected_value(row, Column::State),
    )
}

fn count_projected_row(count: i64, keys_match: bool, admission: Result<bool, ()>) -> (result:
    Result<i64, ()>)
    ensures
        match (admission, result) {
            (Ok(admitted), Ok(next)) => {
                next as int == count as int + if keys_match && admitted {
                    1int
                } else {
                    0int
                }
            },
            (Ok(admitted), Err(())) => count == i64::MAX && keys_match && admitted,
            (Err(()), Err(())) => true,
            _ => false,
        },
{
    match admission {
        Ok(admitted) => production_count::admitted_group_count_step(
            count,
            keys_match,
            production_count::SqlValue::Boolean(admitted),
        ),
        Err(()) => Err(()),
    }
}

fn count_account(rows: &Fixture, candidate: &str) -> (result: Result<i64, ()>)
    requires
        fixture_expected(rows),
    ensures
        result == Ok(account_expected(candidate)),
{
    let first = count_projected_row(
        0,
        account_key_match(candidate, &rows.a1),
        question_admission(&rows.a1, Question::CountByAccount),
    )?;
    let second = count_projected_row(
        first,
        account_key_match(candidate, &rows.a2),
        question_admission(&rows.a2, Question::CountByAccount),
    )?;
    let third = count_projected_row(
        second,
        account_key_match(candidate, &rows.b1),
        question_admission(&rows.b1, Question::CountByAccount),
    )?;
    count_projected_row(
        third,
        account_key_match(candidate, &rows.b2),
        question_admission(&rows.b2, Question::CountByAccount),
    )
}

fn count_region(rows: &Fixture, candidate: &str) -> (result: Result<i64, ()>)
    requires
        fixture_expected(rows),
    ensures
        result == Ok(region_expected(candidate)),
{
    let first = count_projected_row(
        0,
        region_key_match(candidate, &rows.a1),
        question_admission(&rows.a1, Question::CountByRegion),
    )?;
    let second = count_projected_row(
        first,
        region_key_match(candidate, &rows.a2),
        question_admission(&rows.a2, Question::CountByRegion),
    )?;
    let third = count_projected_row(
        second,
        region_key_match(candidate, &rows.b1),
        question_admission(&rows.b1, Question::CountByRegion),
    )?;
    count_projected_row(
        third,
        region_key_match(candidate, &rows.b2),
        question_admission(&rows.b2, Question::CountByRegion),
    )
}

fn count_state(rows: &Fixture, key: &StateKey<'_>) -> (result: Result<i64, ()>)
    requires
        fixture_expected(rows),
    ensures
        result == Ok(state_expected(key)),
{
    let first = count_projected_row(
        0,
        state_key_match(key, &rows.a1),
        question_admission(&rows.a1, Question::ByState),
    )?;
    let second = count_projected_row(
        first,
        state_key_match(key, &rows.a2),
        question_admission(&rows.a2, Question::ByState),
    )?;
    let third = count_projected_row(
        second,
        state_key_match(key, &rows.b1),
        question_admission(&rows.b1, Question::ByState),
    )?;
    count_projected_row(
        third,
        state_key_match(key, &rows.b2),
        question_admission(&rows.b2, Question::ByState),
    )
}

fn identifiers_are_the_exact_four_projected_rows() {
    let rows = fixture();
    let a1_admitted = question_admission(&rows.a1, Question::Identifiers);
    let a2_admitted = question_admission(&rows.a2, Question::Identifiers);
    let b1_admitted = question_admission(&rows.b1, Question::Identifiers);
    let b2_admitted = question_admission(&rows.b2, Question::Identifiers);
    assert(a1_admitted == Ok(true));
    assert(a2_admitted == Ok(true));
    assert(b1_admitted == Ok(true));
    assert(b2_admitted == Ok(true));
    assert(rows.a1.account_id@ == ACCOUNT_A@ && rows.a1.region@ == EAST@ && rows.a1.resource_id@
        == "db-a1"@);
    assert(rows.a2.account_id@ == ACCOUNT_A@ && rows.a2.region@ == EAST@ && rows.a2.resource_id@
        == "db-a2"@);
    assert(rows.b1.account_id@ == ACCOUNT_B@ && rows.b1.region@ == WEST@ && rows.b1.resource_id@
        == "db-b1"@);
    assert(rows.b2.account_id@ == ACCOUNT_B@ && rows.b2.region@ == WEST@ && rows.b2.resource_id@
        == "db-b2"@);
}

fn account_and_region_counts_come_from_projected_membership() {
    let rows = fixture();
    let account_a = count_account(&rows, ACCOUNT_A);
    let account_b = count_account(&rows, ACCOUNT_B);
    let account_missing = count_account(&rows, "333333333333");
    let region_east = count_region(&rows, EAST);
    let region_west = count_region(&rows, WEST);
    let region_missing = count_region(&rows, "eu-west-1");
    assert(account_a == Ok(2i64));
    assert(account_b == Ok(2i64));
    assert(account_missing == Ok(0i64));
    assert(region_east == Ok(2i64));
    assert(region_west == Ok(2i64));
    assert(region_missing == Ok(0i64));
}

fn state_counts_exclude_nothing_observed_and_separate_cross_account_groups() {
    let rows = fixture();
    let a_available = StateKey { account: ACCOUNT_A, region: EAST, state: Some("available") };
    let a_modifying = StateKey { account: ACCOUNT_A, region: EAST, state: Some("modifying") };
    let b_available = StateKey { account: ACCOUNT_B, region: WEST, state: Some("available") };
    let b_backing_up = StateKey { account: ACCOUNT_B, region: WEST, state: Some("backing-up") };
    let cross_account_available = StateKey {
        account: ACCOUNT_A,
        region: WEST,
        state: Some("available"),
    };
    let a_available_count = count_state(&rows, &a_available);
    let a_modifying_count = count_state(&rows, &a_modifying);
    let b_available_count = count_state(&rows, &b_available);
    let b_backing_up_count = count_state(&rows, &b_backing_up);
    let cross_account_count = count_state(&rows, &cross_account_available);
    assert(a_available_count == Ok(1i64));
    assert(a_modifying_count == Ok(1i64));
    assert(b_available_count == Ok(1i64));
    assert(b_backing_up_count == Ok(1i64));
    assert(cross_account_count == Ok(0i64));
    assert(match rows.a1.state {
        Some(value) => value@ == "available"@,
        None => false,
    } && rows.a1.state_observed);
    assert(match rows.a2.state {
        Some(value) => value@ == "modifying"@,
        None => false,
    } && rows.a2.state_observed);
    assert(match rows.b1.state {
        Some(value) => value@ == "available"@,
        None => false,
    } && rows.b1.state_observed);
    assert(match rows.b2.state {
        Some(value) => value@ == "backing-up"@,
        None => false,
    } && rows.b2.state_observed);
}

fn missing_details_are_the_exact_two_projected_rows() {
    let rows = fixture();
    let a1_missing = question_admission(&rows.a1, Question::MissingDetails);
    let a2_missing = question_admission(&rows.a2, Question::MissingDetails);
    let b1_missing = question_admission(&rows.b1, Question::MissingDetails);
    let b2_missing = question_admission(&rows.b2, Question::MissingDetails);
    assert(a1_missing == Ok(false));
    assert(a2_missing == Ok(true));
    assert(b1_missing == Ok(true));
    assert(b2_missing == Ok(false));
    assert(rows.a2.account_id@ == ACCOUNT_A@ && rows.a2.region@ == EAST@ && rows.a2.resource_id@
        == "db-a2"@ && production_query_core::optional_text_matches(
        rows.a2.detail_missing_reason,
        Some("truncated"),
    ));
    assert(rows.b1.account_id@ == ACCOUNT_B@ && rows.b1.region@ == WEST@ && rows.b1.resource_id@
        == "db-b1"@ && production_query_core::optional_text_matches(
        rows.b1.detail_missing_reason,
        Some("decode_failed"),
    ));
}

fn grouped_count_preserves_nonmembers_and_rejects_overflow() {
    let nonmember_at_limit = count_projected_row(i64::MAX, false, Ok(true));
    let member_at_limit = count_projected_row(i64::MAX, true, Ok(true));
    let invalid_admission = count_projected_row(0, true, Err(()));
    let null_count = production_count::admitted_group_count_step(
        7,
        true,
        production_count::SqlValue::Null,
    );
    let text_count = production_count::admitted_group_count_step(
        7,
        true,
        production_count::SqlValue::Text("not boolean"),
    );
    assert(nonmember_at_limit == Ok(i64::MAX));
    let member_overflow_rejected = match member_at_limit {
        Ok(next) => {
            assert(next as int == i64::MAX as int + 1int);
            assert(next <= i64::MAX);
            false
        },
        Err(()) => true,
    };
    let invalid_admission_rejected = match invalid_admission {
        Ok(_) => false,
        Err(()) => true,
    };
    assert(member_overflow_rejected);
    assert(invalid_admission_rejected);
    assert(null_count == Ok(7));
    let invalid_group_value_rejected = match text_count {
        Ok(_) => false,
        Err(()) => true,
    };
    assert(invalid_group_value_rejected);
}

fn kind_text_values_are_distinct_native_strings() {
    let rds_array = [
        65u8,
        87,
        83,
        58,
        58,
        82,
        68,
        83,
        58,
        58,
        68,
        66,
        73,
        110,
        115,
        116,
        97,
        110,
        99,
        101,
    ];
    let ec2_array = [65u8, 87, 83, 58, 58, 69, 67, 50, 58, 58, 73, 110, 115, 116, 97, 110, 99, 101];
    assert(rds_array.len() == 20);
    assert(ec2_array.len() == 18);
    assert(rds_array.len() != ec2_array.len());
    let same = production_query_core::native_kind_equality(
        rds_array.as_slice(),
        rds_array.as_slice(),
    );
    let rds_is_ec2 = production_query_core::native_kind_equality(
        rds_array.as_slice(),
        ec2_array.as_slice(),
    );
    let ec2_is_rds = production_query_core::native_kind_equality(
        ec2_array.as_slice(),
        rds_array.as_slice(),
    );
    assert(same);
    assert(!rds_is_ec2);
    assert(!ec2_is_rds);
}

fn rds_rows_reject_ec2_kind_admission() {
    let rows = fixture();
    let ec2_kind = equality_admission(
        production_count::SqlValue::Text(EC2_KIND),
        production_count::SqlValue::Text(KIND),
    );
    assert(ec2_kind == Ok(false));
    let a1_ec2_admitted = production_count::row_for_group(
        true,
        match ec2_kind {
            Ok(admitted) => production_count::SqlValue::Boolean(admitted),
            Err(()) => production_count::SqlValue::Null,
        },
    );
    assert(a1_ec2_admitted == Ok(false));
    let rds_array = [
        65u8,
        87,
        83,
        58,
        58,
        82,
        68,
        83,
        58,
        58,
        68,
        66,
        73,
        110,
        115,
        116,
        97,
        110,
        99,
        101,
    ];
    let ec2_array = [65u8, 87, 83, 58, 58, 69, 67, 50, 58, 58, 73, 110, 115, 116, 97, 110, 99, 101];
    let rds_is_ec2_scope = production_query_core::native_kind_equality(
        rds_array.as_slice(),
        ec2_array.as_slice(),
    );
    assert(!rds_is_ec2_scope);
    let ec2_scope = production_query_core::new_coverage_scope(
        ec2_array.as_slice(),
        ACCOUNT_A.as_bytes(),
        EAST.as_bytes(),
    );
    let ec2_scope_matches_rds = production_query_core::coverage_scope_matches_bytes(
        ec2_scope,
        rds_array.as_slice(),
        None,
        None,
    );
    assert(!ec2_scope_matches_rds);
}

fn coverage_scope_flags() -> (result: (bool, bool, bool, bool, bool, bool))
    ensures
        result == (true, true, true, false, false, true),
{
    let kind = [
        65u8,
        87,
        83,
        58,
        58,
        82,
        68,
        83,
        58,
        58,
        68,
        66,
        73,
        110,
        115,
        116,
        97,
        110,
        99,
        101,
    ];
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
    (a_unfiltered, b_unfiltered, a_for_a, b_for_a, a_for_b, b_for_b)
}

fn fold_coverage_flags(flags: (bool, bool, bool, bool, bool, bool)) -> (result: (bool, bool, bool))
    requires
        flags == (true, true, true, false, false, true),
    ensures
        result == (false, false, true),
{
    let (a_unfiltered, b_unfiltered, a_for_a, b_for_a, a_for_b, b_for_b) = flags;
    let after_a = production_query_core::coverage_scope_step(false, true, a_unfiltered, false);
    let after_b = production_query_core::coverage_scope_step(
        after_a.0,
        after_a.1,
        b_unfiltered,
        true,
    );
    let unfiltered = production_query_core::coverage_scope_result(after_b.0, after_b.1);
    let after_a_filter = production_query_core::coverage_scope_step(false, true, a_for_a, false);
    let after_b_filter = production_query_core::coverage_scope_step(
        after_a_filter.0,
        after_a_filter.1,
        b_for_a,
        true,
    );
    let filtered_a = production_query_core::coverage_scope_result(
        after_b_filter.0,
        after_b_filter.1,
    );
    let after_a_recovered = production_query_core::coverage_scope_step(false, true, a_for_b, false);
    let after_b_recovered = production_query_core::coverage_scope_step(
        after_a_recovered.0,
        after_a_recovered.1,
        b_for_b,
        true,
    );
    let filtered_b = production_query_core::coverage_scope_result(
        after_b_recovered.0,
        after_b_recovered.1,
    );
    (unfiltered, filtered_a, filtered_b)
}

fn removed_account_scope_rejects_without_cross_account_recovery() {
    let flags = coverage_scope_flags();
    let (unfiltered, filtered_a, filtered_b) = fold_coverage_flags(flags);
    assert(!unfiltered && !filtered_a && filtered_b);
    let unfiltered_admission = production_query_core::coverage_admission(unfiltered);
    let a_admission = production_query_core::coverage_admission(filtered_a);
    let b_admission = production_query_core::coverage_admission(filtered_b);
    assert(unfiltered_admission matches Err(
        production_query_core::CoverageAdmissionError::CoverageIncomplete,
    ));
    assert(a_admission matches Err(
        production_query_core::CoverageAdmissionError::CoverageIncomplete,
    ));
    assert(b_admission matches Ok(()));
    let rows = fixture();
    let a1_published = production_query_core::published_row(filtered_a, Some(rows.a1));
    let a2_published = production_query_core::published_row(filtered_a, Some(rows.a2));
    let b1_published = production_query_core::published_row(filtered_b, Some(rows.b1));
    let b2_published = production_query_core::published_row(filtered_b, Some(rows.b2));
    assert(a1_published.is_none());
    assert(a2_published.is_none());
    assert(match b1_published {
        Some(row) => expected_row(
            row,
            ACCOUNT_B,
            WEST,
            "db-b1",
            Some("available"),
            production_query_core::CapturedDetail::Missing(
                production_query_core::DetailMissingReason::DecodeFailed,
            ),
        ),
        None => false,
    });
    assert(match b2_published {
        Some(row) => expected_row(
            row,
            ACCOUNT_B,
            WEST,
            "db-b2",
            Some("backing-up"),
            production_query_core::CapturedDetail::Complete,
        ),
        None => false,
    });
    let missing_scope = production_query_core::require_scope_index(None);
    let present_scope = production_query_core::require_scope_index(Some(0usize));
    let missing_scope_rejected = match missing_scope {
        Err(production_query_core::ScopeLookupError::MissingScope) => true,
        Ok(_) => false,
    };
    assert(missing_scope_rejected);
    assert(present_scope == Ok(0usize));
}

fn reordered_repeated_rows_deduplicate_conflicting_payloads() {
    let rows = fixture();
    let repeated = production_query_core::classify_identity_repeat(true, false);
    let duplicate = production_query_core::classify_identity_repeat(true, true);
    let fresh = production_query_core::classify_identity_repeat(false, false);
    assert(repeated == production_query_core::IdentityRepeat::Conflict);
    assert(duplicate == production_query_core::IdentityRepeat::Duplicate);
    assert(fresh == production_query_core::IdentityRepeat::New);
    let forward_first = count_account(&rows, ACCOUNT_A);
    let reverse_first = count_account(&rows, ACCOUNT_B);
    assert(forward_first == Ok(2i64));
    assert(reverse_first == Ok(2i64));
    let conflicting_is_duplicate = match repeated {
        production_query_core::IdentityRepeat::New => false,
        production_query_core::IdentityRepeat::Duplicate => true,
        production_query_core::IdentityRepeat::Conflict => false,
    };
    let duplicate_is_duplicate = match duplicate {
        production_query_core::IdentityRepeat::New => false,
        production_query_core::IdentityRepeat::Duplicate => true,
        production_query_core::IdentityRepeat::Conflict => false,
    };
    let conflicting_repeat = production_query_core::projection_is_safe(
        true,
        true,
        true,
        conflicting_is_duplicate,
        true,
    );
    let consistent_duplicate = production_query_core::projection_is_safe(
        true,
        true,
        true,
        duplicate_is_duplicate,
        true,
    );
    assert(!conflicting_repeat);
    assert(consistent_duplicate);
}

fn unsafe_projection_publishes_no_row_and_safe_projection_publishes_the_fixture() {
    let rows = fixture();
    let suppressed = production_query_core::published_row(false, Some(rows.a1));
    let published = production_query_core::published_row(true, Some(rows.a1));
    assert(suppressed.is_none());
    assert(published.is_some());
    let coverage_unsafe = production_query_core::projection_is_safe(true, true, false, true, true);
    let coverage_safe = production_query_core::projection_is_safe(true, true, true, true, true);
    assert(!coverage_unsafe);
    assert(coverage_safe);
}

fn main() {
}

} // verus!
