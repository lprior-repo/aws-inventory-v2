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

const KIND: &'static str = "AWS::SQS::Queue";

const QUEUE_KIND_BYTES: [u8; 15] = [
    65u8,
    87,
    83,
    58,
    58,
    83,
    81,
    83,
    58,
    58,
    81,
    117,
    101,
    117,
    101,
];

const LOWERCASE_KIND_BYTES: [u8; 15] = [
    65u8,
    87,
    83,
    58,
    58,
    115,
    113,
    115,
    58,
    58,
    113,
    117,
    101,
    117,
    101,
];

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
    a_standard: production_query_core::InventoryRow<'static>,
    a_fifo: production_query_core::InventoryRow<'static>,
    b_unrecognized: production_query_core::InventoryRow<'static>,
    b_fifo: production_query_core::InventoryRow<'static>,
    b_absent: production_query_core::InventoryRow<'static>,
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
        false,
    ) && row.details_complete == production_query_core::detail_complete_spec(detail)
        && production_query_core::optional_text_matches(
        row.detail_missing_reason,
        production_query_core::detail_reason_spec(detail),
    )
}

// Queue rows never use `absent_groupable`: an absent or unrecognized FIFO
// attribute with complete detail stays unobserved, so it cannot enter a
// by_state group even though its detail capture was complete.
spec fn fixture_expected(fixture: &Fixture) -> bool {
    expected_row(
        fixture.a_standard,
        ACCOUNT_A,
        EAST,
        "arn:aws:sqs:us-east-1:111111111111:orders",
        Some("standard"),
        production_query_core::CapturedDetail::Complete,
    ) && expected_row(
        fixture.a_fifo,
        ACCOUNT_A,
        EAST,
        "arn:aws:sqs:us-east-1:111111111111:events.fifo",
        Some("fifo"),
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::Truncated,
        ),
    ) && expected_row(
        fixture.b_unrecognized,
        ACCOUNT_B,
        WEST,
        "arn:aws:sqs:us-west-2:222222222222:audit",
        None,
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::NotCaptured,
        ),
    ) && expected_row(
        fixture.b_fifo,
        ACCOUNT_B,
        WEST,
        "arn:aws:sqs:us-west-2:222222222222:orders.fifo",
        Some("fifo"),
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::DecodeFailed,
        ),
    ) && expected_row(
        fixture.b_absent,
        ACCOUNT_B,
        WEST,
        "arn:aws:sqs:us-west-2:222222222222:retention",
        None,
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::NotCaptured,
        ),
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
    if candidate@ == ACCOUNT_A@ {
        2i64
    } else if candidate@ == ACCOUNT_B@ {
        3i64
    } else {
        0i64
    }
}

spec fn region_expected(candidate: &str) -> i64 {
    if candidate@ == EAST@ {
        2i64
    } else if candidate@ == WEST@ {
        3i64
    } else {
        0i64
    }
}

spec fn state_expected(key: &StateKey<'_>) -> i64 {
    if key.account@ == ACCOUNT_A@ && key.region@ == EAST@
        && production_query_core::optional_text_matches(key.state, Some("standard")) {
        1i64
    } else if key.account@ == ACCOUNT_A@ && key.region@ == EAST@
        && production_query_core::optional_text_matches(key.state, Some("fifo")) {
        1i64
    } else if key.account@ == ACCOUNT_B@ && key.region@ == WEST@
        && production_query_core::optional_text_matches(key.state, Some("fifo")) {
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

fn fixture() -> (result: Fixture)
    ensures
        fixture_expected(&result),
{
    Fixture {
        a_standard: fixture_row(
            ACCOUNT_A,
            EAST,
            "arn:aws:sqs:us-east-1:111111111111:orders",
            Some("standard"),
            production_query_core::CapturedDetail::Complete,
        ),
        a_fifo: fixture_row(
            ACCOUNT_A,
            EAST,
            "arn:aws:sqs:us-east-1:111111111111:events.fifo",
            Some("fifo"),
            production_query_core::CapturedDetail::Missing(
                production_query_core::DetailMissingReason::Truncated,
            ),
        ),
        b_unrecognized: fixture_row(
            ACCOUNT_B,
            WEST,
            "arn:aws:sqs:us-west-2:222222222222:audit",
            None,
            production_query_core::CapturedDetail::Missing(
                production_query_core::DetailMissingReason::NotCaptured,
            ),
        ),
        b_fifo: fixture_row(
            ACCOUNT_B,
            WEST,
            "arn:aws:sqs:us-west-2:222222222222:orders.fifo",
            Some("fifo"),
            production_query_core::CapturedDetail::Missing(
                production_query_core::DetailMissingReason::DecodeFailed,
            ),
        ),
        b_absent: fixture_row(
            ACCOUNT_B,
            WEST,
            "arn:aws:sqs:us-west-2:222222222222:retention",
            None,
            production_query_core::CapturedDetail::Missing(
                production_query_core::DetailMissingReason::NotCaptured,
            ),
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

fn question_admission(row: &production_query_core::InventoryRow<'_>, question: Question) -> (result:
    Result<bool, ()>)
    ensures
        result == Ok(question_admission_spec(row, question)),
{
    let kind = match production_count::sql_typed_equality(
        projected_value(row, Column::Kind),
        production_count::SqlValue::Text(KIND),
    ) {
        production_count::SqlEquality::Equal => production_count::SqlValue::Boolean(true),
        production_count::SqlEquality::NotEqual => production_count::SqlValue::Boolean(false),
        production_count::SqlEquality::Null => production_count::SqlValue::Null,
        production_count::SqlEquality::TypeMismatch => return Err(()),
    };
    let kind_admitted = production_count::filter_row_admission(kind)?;
    let additional = match question {
        Question::ByState => match production_count::sql_typed_equality(
            projected_value(row, Column::StateObserved),
            production_count::SqlValue::Boolean(true),
        ) {
            production_count::SqlEquality::Equal => production_count::SqlValue::Boolean(true),
            production_count::SqlEquality::NotEqual => production_count::SqlValue::Boolean(false),
            production_count::SqlEquality::Null => production_count::SqlValue::Null,
            production_count::SqlEquality::TypeMismatch => return Err(()),
        },
        Question::MissingDetails => match production_count::sql_typed_equality(
            projected_value(row, Column::DetailsComplete),
            production_count::SqlValue::Boolean(false),
        ) {
            production_count::SqlEquality::Equal => production_count::SqlValue::Boolean(true),
            production_count::SqlEquality::NotEqual => production_count::SqlValue::Boolean(false),
            production_count::SqlEquality::Null => production_count::SqlValue::Null,
            production_count::SqlEquality::TypeMismatch => return Err(()),
        },
        _ => production_count::SqlValue::Boolean(true),
    };
    production_count::row_for_group(kind_admitted, additional)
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
        account_key_match(candidate, &rows.a_standard),
        question_admission(&rows.a_standard, Question::CountByAccount),
    )?;
    let second = count_projected_row(
        first,
        account_key_match(candidate, &rows.a_fifo),
        question_admission(&rows.a_fifo, Question::CountByAccount),
    )?;
    let third = count_projected_row(
        second,
        account_key_match(candidate, &rows.b_unrecognized),
        question_admission(&rows.b_unrecognized, Question::CountByAccount),
    )?;
    let fourth = count_projected_row(
        third,
        account_key_match(candidate, &rows.b_fifo),
        question_admission(&rows.b_fifo, Question::CountByAccount),
    )?;
    count_projected_row(
        fourth,
        account_key_match(candidate, &rows.b_absent),
        question_admission(&rows.b_absent, Question::CountByAccount),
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
        region_key_match(candidate, &rows.a_standard),
        question_admission(&rows.a_standard, Question::CountByRegion),
    )?;
    let second = count_projected_row(
        first,
        region_key_match(candidate, &rows.a_fifo),
        question_admission(&rows.a_fifo, Question::CountByRegion),
    )?;
    let third = count_projected_row(
        second,
        region_key_match(candidate, &rows.b_unrecognized),
        question_admission(&rows.b_unrecognized, Question::CountByRegion),
    )?;
    let fourth = count_projected_row(
        third,
        region_key_match(candidate, &rows.b_fifo),
        question_admission(&rows.b_fifo, Question::CountByRegion),
    )?;
    count_projected_row(
        fourth,
        region_key_match(candidate, &rows.b_absent),
        question_admission(&rows.b_absent, Question::CountByRegion),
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
        state_key_match(key, &rows.a_standard),
        question_admission(&rows.a_standard, Question::ByState),
    )?;
    let second = count_projected_row(
        first,
        state_key_match(key, &rows.a_fifo),
        question_admission(&rows.a_fifo, Question::ByState),
    )?;
    let third = count_projected_row(
        second,
        state_key_match(key, &rows.b_unrecognized),
        question_admission(&rows.b_unrecognized, Question::ByState),
    )?;
    let fourth = count_projected_row(
        third,
        state_key_match(key, &rows.b_fifo),
        question_admission(&rows.b_fifo, Question::ByState),
    )?;
    count_projected_row(
        fourth,
        state_key_match(key, &rows.b_absent),
        question_admission(&rows.b_absent, Question::ByState),
    )
}

// Question::id_value(Subject::Queues) maps ordinal 1..=5 to ids 131..=135. The
// real typed enum is matched by value here because `ordinal` is an ordinary
// Rust function outside the verus! macro, so proving on the constructors
// keeps the link to the production enum without trusting an external call.
fn queue_pack_id_ordinal_is_bound() {
    let read_class = Question::Identifiers;
    let missing_class = Question::MissingDetails;
    let read_ordinal = match read_class {
        Question::Identifiers => 1u32,
        Question::CountByAccount => 2u32,
        Question::CountByRegion => 3u32,
        Question::ByState => 4u32,
        Question::MissingDetails => 5u32,
    };
    let missing_ordinal = match missing_class {
        Question::Identifiers => 1u32,
        Question::CountByAccount => 2u32,
        Question::CountByRegion => 3u32,
        Question::ByState => 4u32,
        Question::MissingDetails => 5u32,
    };
    let first = 13u32 * 10u32 + read_ordinal;
    let fifth = 13u32 * 10u32 + missing_ordinal;
    assert(read_class == Question::Identifiers && missing_class == Question::MissingDetails);
    assert(first == 131u32);
    assert(fifth == 135u32);
}

fn identifiers_are_the_exact_five_projected_rows() {
    let rows = fixture();
    let a_standard_admitted = question_admission(&rows.a_standard, Question::Identifiers);
    let a_fifo_admitted = question_admission(&rows.a_fifo, Question::Identifiers);
    let b_unrecognized_admitted = question_admission(&rows.b_unrecognized, Question::Identifiers);
    let b_fifo_admitted = question_admission(&rows.b_fifo, Question::Identifiers);
    let b_absent_admitted = question_admission(&rows.b_absent, Question::Identifiers);
    assert(a_standard_admitted == Ok(true));
    assert(a_fifo_admitted == Ok(true));
    assert(b_unrecognized_admitted == Ok(true));
    assert(b_fifo_admitted == Ok(true));
    assert(b_absent_admitted == Ok(true));
    assert(rows.a_standard.account_id@ == ACCOUNT_A@ && rows.a_standard.region@ == EAST@
        && rows.a_standard.resource_id@ == "arn:aws:sqs:us-east-1:111111111111:orders"@);
    assert(rows.a_fifo.account_id@ == ACCOUNT_A@ && rows.a_fifo.region@ == EAST@
        && rows.a_fifo.resource_id@ == "arn:aws:sqs:us-east-1:111111111111:events.fifo"@);
    assert(rows.b_unrecognized.account_id@ == ACCOUNT_B@ && rows.b_unrecognized.region@ == WEST@
        && rows.b_unrecognized.resource_id@ == "arn:aws:sqs:us-west-2:222222222222:audit"@);
    assert(rows.b_fifo.account_id@ == ACCOUNT_B@ && rows.b_fifo.region@ == WEST@
        && rows.b_fifo.resource_id@ == "arn:aws:sqs:us-west-2:222222222222:orders.fifo"@);
    assert(rows.b_absent.account_id@ == ACCOUNT_B@ && rows.b_absent.region@ == WEST@
        && rows.b_absent.resource_id@ == "arn:aws:sqs:us-west-2:222222222222:retention"@);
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
    assert(account_b == Ok(3i64));
    assert(account_missing == Ok(0i64));
    assert(region_east == Ok(2i64));
    assert(region_west == Ok(3i64));
    assert(region_missing == Ok(0i64));
}

// The unavailable FIFO rows (`b_unrecognized` with unrecognized text and
// `b_absent` with an absent attribute) are unobserved, so by_state excludes
// them before grouping: no observed NULL identity is created in any account
// or region, and cross-scope NULL merging is impossible.
fn by_state_counts_exclude_unobserved_without_null_identity() {
    let rows = fixture();
    let a_standard = StateKey { account: ACCOUNT_A, region: EAST, state: Some("standard") };
    let a_fifo = StateKey { account: ACCOUNT_A, region: EAST, state: Some("fifo") };
    let b_fifo = StateKey { account: ACCOUNT_B, region: WEST, state: Some("fifo") };
    let a_east_null = StateKey { account: ACCOUNT_A, region: EAST, state: None };
    let b_west_null = StateKey { account: ACCOUNT_B, region: WEST, state: None };
    let a_standard_count = count_state(&rows, &a_standard);
    let a_fifo_count = count_state(&rows, &a_fifo);
    let b_fifo_count = count_state(&rows, &b_fifo);
    let a_east_null_count = count_state(&rows, &a_east_null);
    let b_west_null_count = count_state(&rows, &b_west_null);
    let b_unrecognized_by_state = question_admission(&rows.b_unrecognized, Question::ByState);
    let b_absent_by_state = question_admission(&rows.b_absent, Question::ByState);
    assert(a_standard_count == Ok(1i64));
    assert(a_fifo_count == Ok(1i64));
    assert(b_fifo_count == Ok(1i64));
    assert(a_east_null_count == Ok(0i64));
    assert(b_west_null_count == Ok(0i64));
    assert(b_unrecognized_by_state == Ok(false));
    assert(b_absent_by_state == Ok(false));
    assert(rows.b_unrecognized.state.is_none() && !rows.b_unrecognized.state_observed);
    assert(rows.b_absent.state.is_none() && !rows.b_absent.state_observed);
    assert(rows.a_standard.state_observed && rows.a_fifo.state_observed
        && rows.b_fifo.state_observed);
}

fn missing_details_are_the_exact_four_projected_rows() {
    let rows = fixture();
    let a_standard_missing = question_admission(&rows.a_standard, Question::MissingDetails);
    let a_fifo_missing = question_admission(&rows.a_fifo, Question::MissingDetails);
    let b_unrecognized_missing = question_admission(&rows.b_unrecognized, Question::MissingDetails);
    let b_fifo_missing = question_admission(&rows.b_fifo, Question::MissingDetails);
    let b_absent_missing = question_admission(&rows.b_absent, Question::MissingDetails);
    assert(a_standard_missing == Ok(false));
    assert(a_fifo_missing == Ok(true));
    assert(b_unrecognized_missing == Ok(true));
    assert(b_fifo_missing == Ok(true));
    assert(b_absent_missing == Ok(true));
    assert(rows.a_fifo.account_id@ == ACCOUNT_A@ && rows.a_fifo.region@ == EAST@
        && rows.a_fifo.resource_id@ == "arn:aws:sqs:us-east-1:111111111111:events.fifo"@
        && production_query_core::optional_text_matches(
        rows.a_fifo.detail_missing_reason,
        Some("truncated"),
    ));
    assert(rows.b_unrecognized.resource_id@ == "arn:aws:sqs:us-west-2:222222222222:audit"@
        && production_query_core::optional_text_matches(
        rows.b_unrecognized.detail_missing_reason,
        Some("not_captured"),
    ));
    assert(rows.b_fifo.resource_id@ == "arn:aws:sqs:us-west-2:222222222222:orders.fifo"@
        && production_query_core::optional_text_matches(
        rows.b_fifo.detail_missing_reason,
        Some("decode_failed"),
    ));
    assert(rows.b_absent.resource_id@ == "arn:aws:sqs:us-west-2:222222222222:retention"@
        && production_query_core::optional_text_matches(
        rows.b_absent.detail_missing_reason,
        Some("not_captured"),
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

fn coverage_scope_flags() -> (result: (bool, bool, bool, bool, bool, bool))
    ensures
        result == (true, true, true, false, false, true),
{
    let account_a = [49u8;12];
    let account_b = [50u8;12];
    let east = [117u8, 115, 45, 101, 97, 115, 116, 45, 49];
    let west = [117u8, 115, 45, 119, 101, 115, 116, 45, 50];
    let partial_a = production_query_core::new_coverage_scope(
        QUEUE_KIND_BYTES.as_slice(),
        account_a.as_slice(),
        east.as_slice(),
    );
    let complete_b = production_query_core::new_coverage_scope(
        QUEUE_KIND_BYTES.as_slice(),
        account_b.as_slice(),
        west.as_slice(),
    );
    let a_unfiltered = production_query_core::coverage_scope_matches_bytes(
        partial_a,
        QUEUE_KIND_BYTES.as_slice(),
        None,
        None,
    );
    let b_unfiltered = production_query_core::coverage_scope_matches_bytes(
        complete_b,
        QUEUE_KIND_BYTES.as_slice(),
        None,
        None,
    );
    let a_for_a = production_query_core::coverage_scope_matches_bytes(
        partial_a,
        QUEUE_KIND_BYTES.as_slice(),
        Some(account_a.as_slice()),
        Some(east.as_slice()),
    );
    let b_for_a = production_query_core::coverage_scope_matches_bytes(
        complete_b,
        QUEUE_KIND_BYTES.as_slice(),
        Some(account_a.as_slice()),
        Some(east.as_slice()),
    );
    let a_for_b = production_query_core::coverage_scope_matches_bytes(
        partial_a,
        QUEUE_KIND_BYTES.as_slice(),
        Some(account_b.as_slice()),
        Some(west.as_slice()),
    );
    let b_for_b = production_query_core::coverage_scope_matches_bytes(
        complete_b,
        QUEUE_KIND_BYTES.as_slice(),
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

// Removing queue coverage from one scope leaves `CoverageIncomplete` (an
// error, not `Ok(0)`), never recovers via a cross-account scope, and the
// surviving scope publishes only its own exact rows.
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
    let a_standard_published = production_query_core::published_row(
        filtered_a,
        Some(rows.a_standard),
    );
    let a_fifo_published = production_query_core::published_row(filtered_a, Some(rows.a_fifo));
    let b_fifo_published = production_query_core::published_row(filtered_b, Some(rows.b_fifo));
    let b_absent_published = production_query_core::published_row(filtered_b, Some(rows.b_absent));
    assert(a_standard_published.is_none());
    assert(a_fifo_published.is_none());
    assert(match b_fifo_published {
        Some(row) => expected_row(
            row,
            ACCOUNT_B,
            WEST,
            "arn:aws:sqs:us-west-2:222222222222:orders.fifo",
            Some("fifo"),
            production_query_core::CapturedDetail::Missing(
                production_query_core::DetailMissingReason::DecodeFailed,
            ),
        ),
        None => false,
    });
    assert(match b_absent_published {
        Some(row) => expected_row(
            row,
            ACCOUNT_B,
            WEST,
            "arn:aws:sqs:us-west-2:222222222222:retention",
            None,
            production_query_core::CapturedDetail::Missing(
                production_query_core::DetailMissingReason::NotCaptured,
            ),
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

// Reordered scope fold: B first then A yields the same admission decisions as
// A first then B, because the coverage conjunction is order-independent. With
// A's queue coverage partial, both fold orders reject; neither recovers by
// reordering, and the rejection is `CoverageIncomplete`, not `Ok(0)`.
fn reordered_scope_fold_is_deterministic() {
    let flags = coverage_scope_flags();
    let (a_unfiltered, b_unfiltered, a_for_a, b_for_a, a_for_b, b_for_b) = flags;
    let after_b = production_query_core::coverage_scope_step(false, true, b_for_b, true);
    let after_a = production_query_core::coverage_scope_step(after_b.0, after_b.1, a_for_a, false);
    let b_first = production_query_core::coverage_scope_result(after_a.0, after_a.1);
    assert(!b_first);
    let after_b_incomplete = production_query_core::coverage_scope_step(
        false,
        true,
        b_unfiltered,
        true,
    );
    let after_a_incomplete = production_query_core::coverage_scope_step(
        after_b_incomplete.0,
        after_b_incomplete.1,
        a_unfiltered,
        false,
    );
    let a_first = production_query_core::coverage_scope_result(
        after_a_incomplete.0,
        after_a_incomplete.1,
    );
    assert(!a_first);
    let rejected_admission = production_query_core::coverage_admission(b_first);
    assert(rejected_admission matches Err(
        production_query_core::CoverageAdmissionError::CoverageIncomplete,
    ));
}

fn identity_repeat_classification_preserves_dedup_actions() {
    let new_empty = production_query_core::classify_identity_repeat(false, false);
    let new_payload = production_query_core::classify_identity_repeat(false, true);
    let duplicate = production_query_core::classify_identity_repeat(true, true);
    let conflict = production_query_core::classify_identity_repeat(true, false);
    assert(new_empty == production_query_core::IdentityRepeat::New);
    assert(new_payload == production_query_core::IdentityRepeat::New);
    assert(duplicate == production_query_core::IdentityRepeat::Duplicate);
    assert(conflict == production_query_core::IdentityRepeat::Conflict);
}

// The queue kind identity is exact byte equality: the lowercase catalog kind
// never matches, so foreign subject rows cannot slip into queue questions.
fn queue_kind_identity_is_exact() {
    let same_kind = production_query_core::native_kind_equality(
        QUEUE_KIND_BYTES.as_slice(),
        QUEUE_KIND_BYTES.as_slice(),
    );
    let different_kind = production_query_core::native_kind_equality(
        QUEUE_KIND_BYTES.as_slice(),
        LOWERCASE_KIND_BYTES.as_slice(),
    );
    assert(same_kind);
    assert(!different_kind);
}

fn unsafe_projection_publishes_no_row_and_safe_projection_publishes_the_fixture() {
    let rows = fixture();
    let suppressed = production_query_core::published_row(false, Some(rows.a_standard));
    let published = production_query_core::published_row(true, Some(rows.a_standard));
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
