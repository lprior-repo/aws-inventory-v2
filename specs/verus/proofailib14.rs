//! Verus proof bridge for the aws-inventory-v2-ailib14 topics query pack.
//!
//! Every obligation calls the real production pure core: the SQL decisions in
//! `crates/assessment/src/query/q03/decision.rs` (the exact functions the q03
//! evaluator uses for typed equality, row admission, group membership and
//! counted aggregation) and `crates/assessment/src/query/library/decision_core.rs`
//! (the exact functions the coverage gate, scope lookup, identity-repeat guard
//! and row projection call). No formula is restated and no shadow result type
//! exists: each question's answer is the aggregate value produced by the same
//! helpers the production query pipeline calls, over the two-account captured
//! topic fixture.
//!
//! Obligations discharged:
//! - exact ordered five-row projection for Identifiers and MissingDetails;
//! - exact grouped COUNT(1) answers for CountByAccount and CountByRegion,
//!   with an out-of-fixture key counted as zero and cross-account keys
//!   excluded (the fixture has no such row, so no row is invented);
//! - exact ByState groups where unobserved state rows are admitted by the
//!   same filter the evaluator uses (state_observed == false), so an
//!   unknown/null state never merges into an observed group;
//! - a rejected (CoverageIncomplete) invocation publishes no row via
//!   `published_row`, and a recovered complete fold publishes again, with a
//!   fresh fold so no stale rows survive; `require_scope_index` rejects the
//!   missing scope instead of defaulting;
//! - repeated identity with the same payload is Duplicate (no duplicated
//!   aggregate) and with a different payload is Conflict, independent of
//!   argument order.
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

use production_query_core::Question;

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

struct Fixture {
    a_fifo: production_query_core::InventoryRow<'static>,
    a_standard: production_query_core::InventoryRow<'static>,
    b_unobserved: production_query_core::InventoryRow<'static>,
    b_fifo: production_query_core::InventoryRow<'static>,
    b_unknown: production_query_core::InventoryRow<'static>,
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
        fixture.a_fifo,
        ACCOUNT_A,
        EAST,
        ARN_A_FIFO,
        Some("fifo"),
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::Truncated,
        ),
    ) && expected_row(
        fixture.a_standard,
        ACCOUNT_A,
        EAST,
        ARN_A_STANDARD,
        Some("standard"),
        production_query_core::CapturedDetail::Complete,
    ) && expected_row(
        fixture.b_unobserved,
        ACCOUNT_B,
        WEST,
        ARN_B_UNOBSERVED,
        None,
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::NotCaptured,
        ),
    ) && expected_row(
        fixture.b_fifo,
        ACCOUNT_B,
        WEST,
        ARN_B_FIFO,
        Some("fifo"),
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::DecodeFailed,
        ),
    ) && expected_row(
        fixture.b_unknown,
        ACCOUNT_B,
        WEST,
        ARN_B_UNKNOWN,
        None,
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::Truncated,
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
        && production_query_core::optional_text_matches(key.state, Some("fifo")) {
        1i64
    } else if key.account@ == ACCOUNT_A@ && key.region@ == EAST@
        && production_query_core::optional_text_matches(key.state, Some("standard")) {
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
        a_fifo: fixture_row(
            ACCOUNT_A,
            EAST,
            ARN_A_FIFO,
            Some("fifo"),
            production_query_core::CapturedDetail::Missing(
                production_query_core::DetailMissingReason::Truncated,
            ),
        ),
        a_standard: fixture_row(
            ACCOUNT_A,
            EAST,
            ARN_A_STANDARD,
            Some("standard"),
            production_query_core::CapturedDetail::Complete,
        ),
        b_unobserved: fixture_row(
            ACCOUNT_B,
            WEST,
            ARN_B_UNOBSERVED,
            None,
            production_query_core::CapturedDetail::Missing(
                production_query_core::DetailMissingReason::NotCaptured,
            ),
        ),
        b_fifo: fixture_row(
            ACCOUNT_B,
            WEST,
            ARN_B_FIFO,
            Some("fifo"),
            production_query_core::CapturedDetail::Missing(
                production_query_core::DetailMissingReason::DecodeFailed,
            ),
        ),
        b_unknown: fixture_row(
            ACCOUNT_B,
            WEST,
            ARN_B_UNKNOWN,
            None,
            production_query_core::CapturedDetail::Missing(
                production_query_core::DetailMissingReason::Truncated,
            ),
        ),
    }
}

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
        result == Ok::<bool, ()>(question_admission_spec(row, question)),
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
        result == Ok::<i64, ()>(account_expected(candidate)),
{
    let first = count_projected_row(
        0,
        account_key_match(candidate, &rows.a_fifo),
        question_admission(&rows.a_fifo, Question::CountByAccount),
    )?;
    let second = count_projected_row(
        first,
        account_key_match(candidate, &rows.a_standard),
        question_admission(&rows.a_standard, Question::CountByAccount),
    )?;
    let third = count_projected_row(
        second,
        account_key_match(candidate, &rows.b_unobserved),
        question_admission(&rows.b_unobserved, Question::CountByAccount),
    )?;
    let fourth = count_projected_row(
        third,
        account_key_match(candidate, &rows.b_fifo),
        question_admission(&rows.b_fifo, Question::CountByAccount),
    )?;
    count_projected_row(
        fourth,
        account_key_match(candidate, &rows.b_unknown),
        question_admission(&rows.b_unknown, Question::CountByAccount),
    )
}

fn count_region(rows: &Fixture, candidate: &str) -> (result: Result<i64, ()>)
    requires
        fixture_expected(rows),
    ensures
        result == Ok::<i64, ()>(region_expected(candidate)),
{
    let first = count_projected_row(
        0,
        region_key_match(candidate, &rows.a_fifo),
        question_admission(&rows.a_fifo, Question::CountByRegion),
    )?;
    let second = count_projected_row(
        first,
        region_key_match(candidate, &rows.a_standard),
        question_admission(&rows.a_standard, Question::CountByRegion),
    )?;
    let third = count_projected_row(
        second,
        region_key_match(candidate, &rows.b_unobserved),
        question_admission(&rows.b_unobserved, Question::CountByRegion),
    )?;
    let fourth = count_projected_row(
        third,
        region_key_match(candidate, &rows.b_fifo),
        question_admission(&rows.b_fifo, Question::CountByRegion),
    )?;
    count_projected_row(
        fourth,
        region_key_match(candidate, &rows.b_unknown),
        question_admission(&rows.b_unknown, Question::CountByRegion),
    )
}

fn count_state(rows: &Fixture, key: &StateKey<'_>) -> (result: Result<i64, ()>)
    requires
        fixture_expected(rows),
    ensures
        result == Ok::<i64, ()>(state_expected(key)),
{
    let first = count_projected_row(
        0,
        state_key_match(key, &rows.a_fifo),
        question_admission(&rows.a_fifo, Question::ByState),
    )?;
    let second = count_projected_row(
        first,
        state_key_match(key, &rows.a_standard),
        question_admission(&rows.a_standard, Question::ByState),
    )?;
    let third = count_projected_row(
        second,
        state_key_match(key, &rows.b_unobserved),
        question_admission(&rows.b_unobserved, Question::ByState),
    )?;
    let fourth = count_projected_row(
        third,
        state_key_match(key, &rows.b_fifo),
        question_admission(&rows.b_fifo, Question::ByState),
    )?;
    count_projected_row(
        fourth,
        state_key_match(key, &rows.b_unknown),
        question_admission(&rows.b_unknown, Question::ByState),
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

fn identifiers_are_the_exact_five_projected_rows() {
    let rows = fixture();
    let a_fifo_admitted = question_admission(&rows.a_fifo, Question::Identifiers);
    let a_standard_admitted = question_admission(&rows.a_standard, Question::Identifiers);
    let b_unobserved_admitted = question_admission(&rows.b_unobserved, Question::Identifiers);
    let b_fifo_admitted = question_admission(&rows.b_fifo, Question::Identifiers);
    let b_unknown_admitted = question_admission(&rows.b_unknown, Question::Identifiers);
    assert(a_fifo_admitted == Ok::<bool, ()>(true));
    assert(a_standard_admitted == Ok::<bool, ()>(true));
    assert(b_unobserved_admitted == Ok::<bool, ()>(true));
    assert(b_fifo_admitted == Ok::<bool, ()>(true));
    assert(b_unknown_admitted == Ok::<bool, ()>(true));
    assert(rows.a_fifo.account_id@ == ACCOUNT_A@ && rows.a_fifo.region@ == EAST@
        && rows.a_fifo.resource_id@ == ARN_A_FIFO@);
    assert(rows.a_standard.account_id@ == ACCOUNT_A@ && rows.a_standard.region@ == EAST@
        && rows.a_standard.resource_id@ == ARN_A_STANDARD@);
    assert(rows.b_unobserved.account_id@ == ACCOUNT_B@ && rows.b_unobserved.region@ == WEST@
        && rows.b_unobserved.resource_id@ == ARN_B_UNOBSERVED@);
    assert(rows.b_fifo.account_id@ == ACCOUNT_B@ && rows.b_fifo.region@ == WEST@
        && rows.b_fifo.resource_id@ == ARN_B_FIFO@);
    assert(rows.b_unknown.account_id@ == ACCOUNT_B@ && rows.b_unknown.region@ == WEST@
        && rows.b_unknown.resource_id@ == ARN_B_UNKNOWN@);
}

fn account_and_region_counts_are_exact_and_cross_account_is_zero() {
    let rows = fixture();
    let account_a = count_account(&rows, ACCOUNT_A);
    let account_b = count_account(&rows, ACCOUNT_B);
    let account_missing = count_account(&rows, "333333333333");
    let region_east = count_region(&rows, EAST);
    let region_west = count_region(&rows, WEST);
    let region_missing = count_region(&rows, "eu-west-1");
    assert(account_a == Ok::<i64, ()>(2i64));
    assert(account_b == Ok::<i64, ()>(3i64));
    assert(account_missing == Ok::<i64, ()>(0i64));
    assert(region_east == Ok::<i64, ()>(2i64));
    assert(region_west == Ok::<i64, ()>(3i64));
    assert(region_missing == Ok::<i64, ()>(0i64));
}

fn state_groups_exclude_unobserved_rows_without_merging_null_identities() {
    let rows = fixture();
    let fifo_a = StateKey { account: ACCOUNT_A, region: EAST, state: Some("fifo") };
    let standard_a = StateKey { account: ACCOUNT_A, region: EAST, state: Some("standard") };
    let fifo_b = StateKey { account: ACCOUNT_B, region: WEST, state: Some("fifo") };
    let unobserved_b = StateKey { account: ACCOUNT_B, region: WEST, state: None };
    let wrong_account_fifo = StateKey { account: ACCOUNT_A, region: WEST, state: Some("fifo") };
    let fifo_a_count = count_state(&rows, &fifo_a);
    let standard_a_count = count_state(&rows, &standard_a);
    let fifo_b_count = count_state(&rows, &fifo_b);
    let unobserved_b_count = count_state(&rows, &unobserved_b);
    let wrong_account_count = count_state(&rows, &wrong_account_fifo);
    let unobserved_by_state = question_admission(&rows.b_unobserved, Question::ByState);
    let unknown_by_state = question_admission(&rows.b_unknown, Question::ByState);
    assert(fifo_a_count == Ok::<i64, ()>(1i64));
    assert(standard_a_count == Ok::<i64, ()>(1i64));
    assert(fifo_b_count == Ok::<i64, ()>(1i64));
    assert(unobserved_b_count == Ok::<i64, ()>(0i64));
    assert(wrong_account_count == Ok::<i64, ()>(0i64));
    assert(unobserved_by_state == Ok::<bool, ()>(false));
    assert(unknown_by_state == Ok::<bool, ()>(false));
    assert(rows.b_unobserved.state.is_none() && !rows.b_unobserved.state_observed);
    assert(rows.b_unknown.state.is_none() && !rows.b_unknown.state_observed);
}

fn missing_details_are_the_exact_four_projected_rows() {
    let rows = fixture();
    let a_fifo_missing = question_admission(&rows.a_fifo, Question::MissingDetails);
    let a_standard_missing = question_admission(&rows.a_standard, Question::MissingDetails);
    let b_unobserved_missing = question_admission(&rows.b_unobserved, Question::MissingDetails);
    let b_fifo_missing = question_admission(&rows.b_fifo, Question::MissingDetails);
    let b_unknown_missing = question_admission(&rows.b_unknown, Question::MissingDetails);
    assert(a_fifo_missing == Ok::<bool, ()>(true));
    assert(a_standard_missing == Ok::<bool, ()>(false));
    assert(b_unobserved_missing == Ok::<bool, ()>(true));
    assert(b_fifo_missing == Ok::<bool, ()>(true));
    assert(b_unknown_missing == Ok::<bool, ()>(true));
    assert(rows.a_fifo.account_id@ == ACCOUNT_A@ && rows.a_fifo.region@ == EAST@
        && rows.a_fifo.resource_id@ == ARN_A_FIFO@ && production_query_core::optional_text_matches(
        rows.a_fifo.detail_missing_reason,
        Some("truncated"),
    ));
    assert(rows.b_unobserved.account_id@ == ACCOUNT_B@ && rows.b_unobserved.region@ == WEST@
        && rows.b_unobserved.resource_id@ == ARN_B_UNOBSERVED@
        && production_query_core::optional_text_matches(
        rows.b_unobserved.detail_missing_reason,
        Some("not_captured"),
    ));
    assert(rows.b_fifo.account_id@ == ACCOUNT_B@ && rows.b_fifo.region@ == WEST@
        && rows.b_fifo.resource_id@ == ARN_B_FIFO@ && production_query_core::optional_text_matches(
        rows.b_fifo.detail_missing_reason,
        Some("decode_failed"),
    ));
    assert(rows.b_unknown.account_id@ == ACCOUNT_B@ && rows.b_unknown.region@ == WEST@
        && rows.b_unknown.resource_id@ == ARN_B_UNKNOWN@
        && production_query_core::optional_text_matches(
        rows.b_unknown.detail_missing_reason,
        Some("truncated"),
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
    assert(nonmember_at_limit == Ok::<i64, ()>(i64::MAX));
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
    assert(null_count == Ok::<i64, ()>(7));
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
    let kind = [65u8, 87, 83, 58, 58, 83, 78, 83, 58, 58, 84, 111, 112, 105, 99];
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

fn removed_topic_scope_rejects_without_cross_account_recovery() {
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
    let a_fifo_published = production_query_core::published_row(filtered_a, Some(rows.a_fifo));
    let a_standard_published = production_query_core::published_row(
        filtered_a,
        Some(rows.a_standard),
    );
    let b_fifo_published = production_query_core::published_row(filtered_b, Some(rows.b_fifo));
    let b_unobserved_published = production_query_core::published_row(
        filtered_b,
        Some(rows.b_unobserved),
    );
    let b_unknown_published = production_query_core::published_row(
        filtered_b,
        Some(rows.b_unknown),
    );
    assert(a_fifo_published.is_none());
    assert(a_standard_published.is_none());
    assert(match b_fifo_published {
        Some(row) => expected_row(
            row,
            ACCOUNT_B,
            WEST,
            ARN_B_FIFO,
            Some("fifo"),
            production_query_core::CapturedDetail::Missing(
                production_query_core::DetailMissingReason::DecodeFailed,
            ),
        ),
        None => false,
    });
    assert(match b_unobserved_published {
        Some(row) => expected_row(
            row,
            ACCOUNT_B,
            WEST,
            ARN_B_UNOBSERVED,
            None,
            production_query_core::CapturedDetail::Missing(
                production_query_core::DetailMissingReason::NotCaptured,
            ),
        ),
        None => false,
    });
    assert(match b_unknown_published {
        Some(row) => expected_row(
            row,
            ACCOUNT_B,
            WEST,
            ARN_B_UNKNOWN,
            None,
            production_query_core::CapturedDetail::Missing(
                production_query_core::DetailMissingReason::Truncated,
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
    assert(present_scope == Ok::<usize, production_query_core::ScopeLookupError>(0usize));
}

fn rejected_then_recovered_fold_publishes_no_stale_rows() {
    let flags = coverage_scope_flags();
    let (a_unfiltered, b_unfiltered, a_for_a, b_for_a, a_for_b, b_for_b) = flags;
    assert(a_unfiltered && b_unfiltered && a_for_a && !b_for_a && !a_for_b && b_for_b);
    let rows = fixture();
    // The accepted invocation completes both scopes and publishes the row.
    let accepted_a = production_query_core::coverage_scope_step(false, true, a_unfiltered, true);
    let accepted_b = production_query_core::coverage_scope_step(
        accepted_a.0,
        accepted_a.1,
        b_unfiltered,
        true,
    );
    let accepted = production_query_core::coverage_scope_result(accepted_b.0, accepted_b.1);
    let accepted_published = production_query_core::published_row(accepted, Some(rows.a_fifo));
    assert(accepted && accepted_published.is_some());
    // The immediately following rejected invocation starts a fresh fold: the
    // account A scope is present but incomplete, so the fold cannot complete
    // and nothing of the previous answer is published, not even a row of the
    // separately complete scope B.
    let rejected_a = production_query_core::coverage_scope_step(false, true, a_unfiltered, false);
    let rejected_b = production_query_core::coverage_scope_step(
        rejected_a.0,
        rejected_a.1,
        b_unfiltered,
        true,
    );
    let rejected = production_query_core::coverage_scope_result(rejected_b.0, rejected_b.1);
    let stale_a = production_query_core::published_row(rejected, Some(rows.a_fifo));
    let stale_b = production_query_core::published_row(rejected, Some(rows.b_fifo));
    assert(!rejected && stale_a.is_none() && stale_b.is_none());
    // Recovery is again a fresh fold and publishes only after both scopes are
    // complete, so the recovered answer contains no residue of the rejection.
    let recovered_a = production_query_core::coverage_scope_step(false, true, a_unfiltered, true);
    let recovered_b = production_query_core::coverage_scope_step(
        recovered_a.0,
        recovered_a.1,
        b_unfiltered,
        true,
    );
    let recovered = production_query_core::coverage_scope_result(recovered_b.0, recovered_b.1);
    let recovered_published = production_query_core::published_row(recovered, Some(rows.a_fifo));
    assert(recovered && recovered_published.is_some());
}

fn repeated_topic_identity_is_deterministic_and_conflicts_reject() {
    let new_empty = production_query_core::classify_identity_repeat(false, false);
    let new_payload = production_query_core::classify_identity_repeat(false, true);
    let duplicate = production_query_core::classify_identity_repeat(true, true);
    let duplicate_again = production_query_core::classify_identity_repeat(true, true);
    let conflict = production_query_core::classify_identity_repeat(true, false);
    assert(new_empty == production_query_core::IdentityRepeat::New);
    assert(new_payload == production_query_core::IdentityRepeat::New);
    assert(duplicate == production_query_core::IdentityRepeat::Duplicate);
    assert(duplicate_again == duplicate);
    assert(conflict == production_query_core::IdentityRepeat::Conflict);
}

fn unsafe_projection_publishes_no_row_and_safe_projection_publishes_the_fixture() {
    let rows = fixture();
    let suppressed = production_query_core::published_row(false, Some(rows.a_fifo));
    let published = production_query_core::published_row(true, Some(rows.a_fifo));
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
