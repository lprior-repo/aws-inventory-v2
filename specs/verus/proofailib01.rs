#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/query/q03/decision.rs"]
mod production_count;
#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod production_query_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

// ONE PERMANENT VERUS PROOF OF RECORD for the ailib01 native-instance pack.
//
// The proof is anchored to the real production core (`decision_core.rs`, the
// pure functions called by `library.rs` through `decision.rs`) and the real
// SQL decision helpers (`q03/decision.rs`); nothing is re-declared here.
//
// Contract (bounded decision functions only; this is not a proof of SQL-engine
// execution):
//   Happy  : Run all five questions over the two-account captured fixture
//            => exact independent expected answers for each question.
//   Adverse: Remove instances coverage from the East-A scope => the run is
//            rejected with Err(CoverageIncomplete) (never Ok with zero rows),
//            no cross-account rows, and the complete West scopes still answer
//            exactly; recovery re-publishes the full result.
#[cfg(inventory_verus)]
verus! {

use production_query_core::Question;

const ACCOUNT_A: &'static str = "111111111111";

const ACCOUNT_B: &'static str = "222222222222";

const EAST: &'static str = "us-east-1";

const WEST: &'static str = "us-west-2";

const KIND: &'static str = "AWS::EC2::Instance";

const INSTANCE_KIND_BYTES: [u8; 18] = [
    97u8,
    119,
    115,
    58,
    58,
    101,
    99,
    50,
    58,
    58,
    105,
    110,
    115,
    116,
    97,
    110,
    99,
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
    a1: production_query_core::InventoryRow<'static>,
    a2: production_query_core::InventoryRow<'static>,
    a3: production_query_core::InventoryRow<'static>,
    a4: production_query_core::InventoryRow<'static>,
    a5: production_query_core::InventoryRow<'static>,
    b0: production_query_core::InventoryRow<'static>,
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
    state_observed: bool,
    detail: production_query_core::CapturedDetail,
) -> bool {
    row.account_id@ == account@ && row.region@ == region@ && row.kind@ == KIND@ && row.resource_id@
        == resource_id@ && production_query_core::optional_text_matches(row.state, state)
        && row.state_observed == (state.is_some() || (production_query_core::detail_complete_spec(
        detail,
    ) && state_observed)) && row.details_complete == production_query_core::detail_complete_spec(
        detail,
    ) && production_query_core::optional_text_matches(
        row.detail_missing_reason,
        production_query_core::detail_reason_spec(detail),
    )
}

spec fn fixture_expected(fixture: &Fixture) -> bool {
    &&& expected_row(
        fixture.a1,
        ACCOUNT_A,
        EAST,
        "i-a1",
        Some("running"),
        true,
        production_query_core::CapturedDetail::Complete,
    )
    &&& expected_row(
        fixture.a2,
        ACCOUNT_A,
        EAST,
        "i-a2",
        Some("stopped"),
        true,
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::Truncated,
        ),
    )
    &&& expected_row(
        fixture.a3,
        ACCOUNT_A,
        EAST,
        "i-a3",
        None,
        false,
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::NotCaptured,
        ),
    )
    &&& expected_row(
        fixture.a4,
        ACCOUNT_A,
        EAST,
        "i-a4",
        None,
        true,
        production_query_core::CapturedDetail::Complete,
    )
    &&& expected_row(
        fixture.a5,
        ACCOUNT_A,
        WEST,
        "i-a5",
        Some("stopped"),
        true,
        production_query_core::CapturedDetail::Complete,
    )
    &&& expected_row(
        fixture.b0,
        ACCOUNT_B,
        EAST,
        "i-b0",
        Some("running"),
        true,
        production_query_core::CapturedDetail::Complete,
    )
    &&& expected_row(
        fixture.b1,
        ACCOUNT_B,
        WEST,
        "i-b1",
        Some("running"),
        true,
        production_query_core::CapturedDetail::Complete,
    )
    &&& expected_row(
        fixture.b2,
        ACCOUNT_B,
        WEST,
        "i-b2",
        Some("running"),
        true,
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
    if candidate@ == ACCOUNT_A@ {
        5i64
    } else if candidate@ == ACCOUNT_B@ {
        3i64
    } else {
        0i64
    }
}

spec fn region_expected(candidate: &str) -> i64 {
    if candidate@ == EAST@ {
        5i64
    } else if candidate@ == WEST@ {
        3i64
    } else {
        0i64
    }
}

spec fn state_expected(key: &StateKey<'_>) -> i64 {
    if key.account@ == ACCOUNT_A@ && key.region@ == EAST@
        && production_query_core::optional_text_matches(key.state, Some("running")) {
        1i64
    } else if key.account@ == ACCOUNT_A@ && key.region@ == EAST@
        && production_query_core::optional_text_matches(key.state, Some("stopped")) {
        1i64
    } else if key.account@ == ACCOUNT_A@ && key.region@ == EAST@ && key.state.is_none() {
        1i64
    } else if key.account@ == ACCOUNT_A@ && key.region@ == WEST@
        && production_query_core::optional_text_matches(key.state, Some("stopped")) {
        1i64
    } else if key.account@ == ACCOUNT_B@ && key.region@ == EAST@
        && production_query_core::optional_text_matches(key.state, Some("running")) {
        1i64
    } else if key.account@ == ACCOUNT_B@ && key.region@ == WEST@
        && production_query_core::optional_text_matches(key.state, Some("running")) {
        2i64
    } else {
        0i64
    }
}

fn fixture_row(
    account_id: &'static str,
    region: &'static str,
    resource_id: &'static str,
    state: Option<&'static str>,
    absent_groupable: bool,
    detail: production_query_core::CapturedDetail,
) -> (row: production_query_core::InventoryRow<'static>)
    ensures
        expected_row(row, account_id, region, resource_id, state, absent_groupable, detail),
{
    let detail_projection = production_query_core::project_detail(detail);
    let complete = detail_projection.complete;
    assert(detail_projection.complete == production_query_core::detail_complete_spec(detail));
    assert(production_query_core::optional_text_matches(
        detail_projection.missing_reason,
        production_query_core::detail_reason_spec(detail),
    ));
    let projected_state = production_query_core::project_text_state(
        state,
        complete,
        absent_groupable,
    );
    assert(projected_state.observed == (state.is_some() || (complete && absent_groupable)));
    assert(production_query_core::optional_text_matches(projected_state.value, state));
    let row = production_query_core::project_inventory_row(
        account_id,
        region,
        KIND,
        resource_id,
        projected_state,
        detail,
    );
    assert(row.account_id@ == account_id@);
    assert(row.region@ == region@);
    assert(row.kind@ == KIND@);
    assert(row.resource_id@ == resource_id@);
    assert(production_query_core::optional_text_matches(row.state, state));
    assert(row.state_observed == (state.is_some() || (complete && absent_groupable)));
    assert(row.details_complete == production_query_core::detail_complete_spec(detail));
    assert(production_query_core::optional_text_matches(
        row.detail_missing_reason,
        production_query_core::detail_reason_spec(detail),
    ));
    assert(expected_row(row, account_id, region, resource_id, state, absent_groupable, detail));
    row
}

fn fixture() -> (result: Fixture)
    ensures
        fixture_expected(&result),
{
    Fixture {
        a1: fixture_row(
            ACCOUNT_A,
            EAST,
            "i-a1",
            Some("running"),
            true,
            production_query_core::CapturedDetail::Complete,
        ),
        a2: fixture_row(
            ACCOUNT_A,
            EAST,
            "i-a2",
            Some("stopped"),
            true,
            production_query_core::CapturedDetail::Missing(
                production_query_core::DetailMissingReason::Truncated,
            ),
        ),
        a3: fixture_row(
            ACCOUNT_A,
            EAST,
            "i-a3",
            None,
            false,
            production_query_core::CapturedDetail::Missing(
                production_query_core::DetailMissingReason::NotCaptured,
            ),
        ),
        a4: fixture_row(
            ACCOUNT_A,
            EAST,
            "i-a4",
            None,
            true,
            production_query_core::CapturedDetail::Complete,
        ),
        a5: fixture_row(
            ACCOUNT_A,
            WEST,
            "i-a5",
            Some("stopped"),
            true,
            production_query_core::CapturedDetail::Complete,
        ),
        b0: fixture_row(
            ACCOUNT_B,
            EAST,
            "i-b0",
            Some("running"),
            true,
            production_query_core::CapturedDetail::Complete,
        ),
        b1: fixture_row(
            ACCOUNT_B,
            WEST,
            "i-b1",
            Some("running"),
            true,
            production_query_core::CapturedDetail::Complete,
        ),
        b2: fixture_row(
            ACCOUNT_B,
            WEST,
            "i-b2",
            Some("running"),
            true,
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
    assert(kind_admitted == (row.kind@ == KIND@));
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
    assert(match (question, additional) {
        (Question::ByState, production_count::SqlValue::Boolean(value)) => value
            == row.state_observed,
        (Question::MissingDetails, production_count::SqlValue::Boolean(value)) => value
            == !row.details_complete,
        (
            Question::Identifiers
            | Question::CountByAccount
            | Question::CountByRegion,
            production_count::SqlValue::Boolean(value),
        ) => value,
        _ => false,
    });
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

fn counted_identifiers(rows: &Fixture, index: usize) -> (result: Result<i64, ()>)
    requires
        fixture_expected(rows),
        index < 8usize,
    ensures
        result == Ok(1i64),
{
    let row = fixture_index(rows, index);
    let keys_match = match sql_account_region_kind_id(&row) {
        Ok(keys_match) => keys_match,
        Err(()) => return Err(()),
    };
    count_projected_row(0, keys_match, question_admission(&row, Question::Identifiers))
}

fn fixture_index(rows: &Fixture, index: usize) -> (row: production_query_core::InventoryRow<
    'static,
>)
    requires
        index < 8usize,
    ensures
        fixture_expected_row_at(rows, index, row),
{
    match index {
        0usize => rows.a1,
        1usize => rows.a2,
        2usize => rows.a3,
        3usize => rows.a4,
        4usize => rows.a5,
        5usize => rows.b0,
        6usize => rows.b1,
        _ => rows.b2,
    }
}

spec fn fixture_expected_row_at(
    rows: &Fixture,
    index: usize,
    row: production_query_core::InventoryRow<'_>,
) -> bool {
    index < 8usize && match index {
        0usize => row == rows.a1,
        1usize => row == rows.a2,
        2usize => row == rows.a3,
        3usize => row == rows.a4,
        4usize => row == rows.a5,
        5usize => row == rows.b0,
        6usize => row == rows.b1,
        _ => row == rows.b2,
    }
}

fn sql_account_region_kind_id(row: &production_query_core::InventoryRow<'_>) -> (result: Result<
    bool,
    (),
>)
    requires
        row.account_id@ != ""@,
        row.region@ != ""@,
        row.resource_id@ != ""@,
    ensures
        result == Ok(
            row.account_id@ != ""@ && row.region@ != ""@ && row.kind@ == KIND@ && row.resource_id@
                != ""@,
        ),
{
    let account_admitted = match production_count::sql_typed_equality(
        projected_value(row, Column::Account),
        production_count::SqlValue::Text(""),
    ) {
        production_count::SqlEquality::Equal => production_count::SqlValue::Boolean(false),
        production_count::SqlEquality::NotEqual => production_count::SqlValue::Boolean(true),
        production_count::SqlEquality::Null => production_count::SqlValue::Null,
        production_count::SqlEquality::TypeMismatch => return Err(()),
    };
    let account_admitted = production_count::filter_row_admission(account_admitted)?;
    let region_admitted = match production_count::sql_typed_equality(
        projected_value(row, Column::Region),
        production_count::SqlValue::Text(""),
    ) {
        production_count::SqlEquality::Equal => production_count::SqlValue::Boolean(false),
        production_count::SqlEquality::NotEqual => production_count::SqlValue::Boolean(true),
        production_count::SqlEquality::Null => production_count::SqlValue::Null,
        production_count::SqlEquality::TypeMismatch => return Err(()),
    };
    let region_admitted = production_count::filter_row_admission(region_admitted)?;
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
    let resource_admitted = match production_count::sql_typed_equality(
        projected_value(row, Column::ResourceId),
        production_count::SqlValue::Text(""),
    ) {
        production_count::SqlEquality::Equal => production_count::SqlValue::Boolean(false),
        production_count::SqlEquality::NotEqual => production_count::SqlValue::Boolean(true),
        production_count::SqlEquality::Null => production_count::SqlValue::Null,
        production_count::SqlEquality::TypeMismatch => return Err(()),
    };
    let resource_admitted = production_count::filter_row_admission(resource_admitted)?;
    assert(account_admitted == (row.account_id@ != ""@));
    assert(region_admitted == (row.region@ != ""@));
    assert(kind_admitted == (row.kind@ == KIND@));
    assert(resource_admitted == (row.resource_id@ != ""@));
    Ok(account_admitted && region_admitted && kind_admitted && resource_admitted)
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
        account_key_match(candidate, &rows.a3),
        question_admission(&rows.a3, Question::CountByAccount),
    )?;
    let fourth = count_projected_row(
        third,
        account_key_match(candidate, &rows.a4),
        question_admission(&rows.a4, Question::CountByAccount),
    )?;
    let fifth = count_projected_row(
        fourth,
        account_key_match(candidate, &rows.a5),
        question_admission(&rows.a5, Question::CountByAccount),
    )?;
    let sixth = count_projected_row(
        fifth,
        account_key_match(candidate, &rows.b0),
        question_admission(&rows.b0, Question::CountByAccount),
    )?;
    let seventh = count_projected_row(
        sixth,
        account_key_match(candidate, &rows.b1),
        question_admission(&rows.b1, Question::CountByAccount),
    )?;
    count_projected_row(
        seventh,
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
        region_key_match(candidate, &rows.a3),
        question_admission(&rows.a3, Question::CountByRegion),
    )?;
    let fourth = count_projected_row(
        third,
        region_key_match(candidate, &rows.a4),
        question_admission(&rows.a4, Question::CountByRegion),
    )?;
    let fifth = count_projected_row(
        fourth,
        region_key_match(candidate, &rows.a5),
        question_admission(&rows.a5, Question::CountByRegion),
    )?;
    let sixth = count_projected_row(
        fifth,
        region_key_match(candidate, &rows.b0),
        question_admission(&rows.b0, Question::CountByRegion),
    )?;
    let seventh = count_projected_row(
        sixth,
        region_key_match(candidate, &rows.b1),
        question_admission(&rows.b1, Question::CountByRegion),
    )?;
    count_projected_row(
        seventh,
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
        state_key_match(key, &rows.a3),
        question_admission(&rows.a3, Question::ByState),
    )?;
    let fourth = count_projected_row(
        third,
        state_key_match(key, &rows.a4),
        question_admission(&rows.a4, Question::ByState),
    )?;
    let fifth = count_projected_row(
        fourth,
        state_key_match(key, &rows.a5),
        question_admission(&rows.a5, Question::ByState),
    )?;
    let sixth = count_projected_row(
        fifth,
        state_key_match(key, &rows.b0),
        question_admission(&rows.b0, Question::ByState),
    )?;
    let seventh = count_projected_row(
        sixth,
        state_key_match(key, &rows.b1),
        question_admission(&rows.b1, Question::ByState),
    )?;
    count_projected_row(
        seventh,
        state_key_match(key, &rows.b2),
        question_admission(&rows.b2, Question::ByState),
    )
}

fn identifiers_are_the_exact_eight_projected_rows() {
    let rows = fixture();
    let a1_admitted = question_admission(&rows.a1, Question::Identifiers);
    let a2_admitted = question_admission(&rows.a2, Question::Identifiers);
    let a3_admitted = question_admission(&rows.a3, Question::Identifiers);
    let a4_admitted = question_admission(&rows.a4, Question::Identifiers);
    let a5_admitted = question_admission(&rows.a5, Question::Identifiers);
    let b0_admitted = question_admission(&rows.b0, Question::Identifiers);
    let b1_admitted = question_admission(&rows.b1, Question::Identifiers);
    let b2_admitted = question_admission(&rows.b2, Question::Identifiers);
    assert(a1_admitted == Ok(true));
    assert(a2_admitted == Ok(true));
    assert(a3_admitted == Ok(true));
    assert(a4_admitted == Ok(true));
    assert(a5_admitted == Ok(true));
    assert(b0_admitted == Ok(true));
    assert(b1_admitted == Ok(true));
    assert(b2_admitted == Ok(true));
    let counted_a1 = counted_identifiers(&rows, 0usize);
    let counted_a2 = counted_identifiers(&rows, 1usize);
    let counted_b2 = counted_identifiers(&rows, 7usize);
    assert(counted_a1 == Ok(1i64));
    assert(counted_a2 == Ok(1i64));
    assert(counted_b2 == Ok(1i64));
    assert(rows.a1.account_id@ == ACCOUNT_A@ && rows.a1.region@ == EAST@ && rows.a1.resource_id@
        == "i-a1"@);
    assert(rows.a2.account_id@ == ACCOUNT_A@ && rows.a2.region@ == EAST@ && rows.a2.resource_id@
        == "i-a2"@);
    assert(rows.a3.account_id@ == ACCOUNT_A@ && rows.a3.region@ == EAST@ && rows.a3.resource_id@
        == "i-a3"@);
    assert(rows.a4.account_id@ == ACCOUNT_A@ && rows.a4.region@ == EAST@ && rows.a4.resource_id@
        == "i-a4"@);
    assert(rows.a5.account_id@ == ACCOUNT_A@ && rows.a5.region@ == WEST@ && rows.a5.resource_id@
        == "i-a5"@);
    assert(rows.b0.account_id@ == ACCOUNT_B@ && rows.b0.region@ == EAST@ && rows.b0.resource_id@
        == "i-b0"@);
    assert(rows.b1.account_id@ == ACCOUNT_B@ && rows.b1.region@ == WEST@ && rows.b1.resource_id@
        == "i-b1"@);
    assert(rows.b2.account_id@ == ACCOUNT_B@ && rows.b2.region@ == WEST@ && rows.b2.resource_id@
        == "i-b2"@);
}

fn account_and_region_counts_come_from_projected_membership() {
    let rows = fixture();
    let account_a = count_account(&rows, ACCOUNT_A);
    let account_b = count_account(&rows, ACCOUNT_B);
    let account_missing = count_account(&rows, "333333333333");
    let region_east = count_region(&rows, EAST);
    let region_west = count_region(&rows, WEST);
    let region_missing = count_region(&rows, "eu-west-1");
    assert(account_a == Ok(5i64));
    assert(account_b == Ok(3i64));
    assert(account_missing == Ok(0i64));
    assert(region_east == Ok(5i64));
    assert(region_west == Ok(3i64));
    assert(region_missing == Ok(0i64));
}

fn state_counts_exclude_unobserved_rows_without_merging_null_identities() {
    let rows = fixture();
    let a_e_running = StateKey { account: ACCOUNT_A, region: EAST, state: Some("running") };
    let a_e_stopped = StateKey { account: ACCOUNT_A, region: EAST, state: Some("stopped") };
    let a_w_stopped = StateKey { account: ACCOUNT_A, region: WEST, state: Some("stopped") };
    let b_e_running = StateKey { account: ACCOUNT_B, region: EAST, state: Some("running") };
    let b_w_running = StateKey { account: ACCOUNT_B, region: WEST, state: Some("running") };
    let observed_null = StateKey { account: ACCOUNT_A, region: EAST, state: None };
    let unobserved_null = StateKey { account: ACCOUNT_A, region: EAST, state: None };
    let wrong_account_null = StateKey { account: ACCOUNT_B, region: EAST, state: None };
    let a_e_running_count = count_state(&rows, &a_e_running);
    let a_e_stopped_count = count_state(&rows, &a_e_stopped);
    let a_w_stopped_count = count_state(&rows, &a_w_stopped);
    let b_e_running_count = count_state(&rows, &b_e_running);
    let b_w_running_count = count_state(&rows, &b_w_running);
    let observed_null_count = count_state(&rows, &observed_null);
    let unobserved_null_count = count_state(&rows, &unobserved_null);
    let wrong_account_count = count_state(&rows, &wrong_account_null);
    let a3_by_state = question_admission(&rows.a3, Question::ByState);
    let a4_by_state = question_admission(&rows.a4, Question::ByState);
    assert(a_e_running_count == Ok(1i64));
    assert(a_e_stopped_count == Ok(1i64));
    assert(a_w_stopped_count == Ok(1i64));
    assert(b_e_running_count == Ok(1i64));
    assert(b_w_running_count == Ok(2i64));
    assert(observed_null_count == Ok(1i64));
    assert(unobserved_null_count == Ok(1i64));
    assert(wrong_account_count == Ok(0i64));
    assert(a3_by_state == Ok(false));
    assert(a4_by_state == Ok(true));
    assert(rows.a3.state.is_none() && !rows.a3.state_observed);
    assert(rows.a4.state.is_none() && rows.a4.state_observed);
}

fn missing_details_are_the_exact_two_projected_rows() {
    let rows = fixture();
    let a1_missing = question_admission(&rows.a1, Question::MissingDetails);
    let a2_missing = question_admission(&rows.a2, Question::MissingDetails);
    let a3_missing = question_admission(&rows.a3, Question::MissingDetails);
    let a4_missing = question_admission(&rows.a4, Question::MissingDetails);
    let a5_missing = question_admission(&rows.a5, Question::MissingDetails);
    let b0_missing = question_admission(&rows.b0, Question::MissingDetails);
    let b1_missing = question_admission(&rows.b1, Question::MissingDetails);
    let b2_missing = question_admission(&rows.b2, Question::MissingDetails);
    assert(a1_missing == Ok(false));
    assert(a2_missing == Ok(true));
    assert(a3_missing == Ok(true));
    assert(a4_missing == Ok(false));
    assert(a5_missing == Ok(false));
    assert(b0_missing == Ok(false));
    assert(b1_missing == Ok(false));
    assert(b2_missing == Ok(false));
    assert(rows.a2.account_id@ == ACCOUNT_A@ && rows.a2.region@ == EAST@ && rows.a2.resource_id@
        == "i-a2"@ && production_query_core::optional_text_matches(
        rows.a2.detail_missing_reason,
        Some("truncated"),
    ));
    assert(rows.a3.account_id@ == ACCOUNT_A@ && rows.a3.region@ == EAST@ && rows.a3.resource_id@
        == "i-a3"@ && production_query_core::optional_text_matches(
        rows.a3.detail_missing_reason,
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
        INSTANCE_KIND_BYTES.as_slice(),
        account_a.as_slice(),
        east.as_slice(),
    );
    let complete_b = production_query_core::new_coverage_scope(
        INSTANCE_KIND_BYTES.as_slice(),
        account_b.as_slice(),
        west.as_slice(),
    );
    let a_unfiltered = production_query_core::coverage_scope_matches_bytes(
        partial_a,
        INSTANCE_KIND_BYTES.as_slice(),
        None,
        None,
    );
    let b_unfiltered = production_query_core::coverage_scope_matches_bytes(
        complete_b,
        INSTANCE_KIND_BYTES.as_slice(),
        None,
        None,
    );
    let a_for_a = production_query_core::coverage_scope_matches_bytes(
        partial_a,
        INSTANCE_KIND_BYTES.as_slice(),
        Some(account_a.as_slice()),
        Some(east.as_slice()),
    );
    let b_for_a = production_query_core::coverage_scope_matches_bytes(
        complete_b,
        INSTANCE_KIND_BYTES.as_slice(),
        Some(account_a.as_slice()),
        Some(east.as_slice()),
    );
    let a_for_b = production_query_core::coverage_scope_matches_bytes(
        partial_a,
        INSTANCE_KIND_BYTES.as_slice(),
        Some(account_b.as_slice()),
        Some(west.as_slice()),
    );
    let b_for_b = production_query_core::coverage_scope_matches_bytes(
        complete_b,
        INSTANCE_KIND_BYTES.as_slice(),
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
    let rejected_publication = match a_admission {
        Err(production_query_core::CoverageAdmissionError::CoverageIncomplete) => false,
        Ok(()) => true,
    };
    let recovered_publication = match b_admission {
        Err(production_query_core::CoverageAdmissionError::CoverageIncomplete) => false,
        Ok(()) => true,
    };
    let a1_published = production_query_core::published_row(rejected_publication, Some(rows.a1));
    let a2_published = production_query_core::published_row(rejected_publication, Some(rows.a2));
    let b1_published = production_query_core::published_row(recovered_publication, Some(rows.b1));
    let b2_published = production_query_core::published_row(recovered_publication, Some(rows.b2));
    assert(!rejected_publication && recovered_publication);
    assert(a1_published.is_none());
    assert(a2_published.is_none());
    assert(match b1_published {
        Some(row) => expected_row(
            row,
            ACCOUNT_B,
            WEST,
            "i-b1",
            Some("running"),
            true,
            production_query_core::CapturedDetail::Complete,
        ),
        None => false,
    });
    assert(match b2_published {
        Some(row) => expected_row(
            row,
            ACCOUNT_B,
            WEST,
            "i-b2",
            Some("running"),
            true,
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
    let native_kind = INSTANCE_KIND_BYTES.as_slice();
    let uppercase_kind = [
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
    let same = production_query_core::native_kind_equality(
        native_kind,
        INSTANCE_KIND_BYTES.as_slice(),
    );
    let different = production_query_core::native_kind_equality(
        native_kind,
        uppercase_kind.as_slice(),
    );
    assert(same);
    assert(!different);
}

// Single proof of record tying the happy and adverse claims to the production
// core and SQL decisions.
fn five_questions_over_fixture_and_removed_scope() {
    identifiers_are_the_exact_eight_projected_rows();
    account_and_region_counts_come_from_projected_membership();
    state_counts_exclude_unobserved_rows_without_merging_null_identities();
    missing_details_are_the_exact_two_projected_rows();
    grouped_count_preserves_nonmembers_and_rejects_overflow();
    removed_account_scope_rejects_without_cross_account_recovery();
    identity_repeat_classification_preserves_dedup_actions();
    unsafe_projection_publishes_no_row_and_safe_projection_publishes_the_fixture();
}

fn main() {
}

} // verus!
