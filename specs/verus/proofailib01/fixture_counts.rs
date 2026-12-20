#![forbid(unsafe_code)]

// Fixture and counting infrastructure for the ailib01 native-instance pack's
// permanent proof of record, factored out of the pack's proof file so each
// file stays under the 1,000-line policy. Every item here is anchored to the
// real production core (`decision_core.rs`, the pure functions called by
// `library.rs` through `decision.rs`) and the real SQL decision helpers
// (`q03/decision.rs`); nothing is re-declared. The production modules stay
// declared once in the parent proof file; this module reaches them through
// `super`. The parent file owns the witness functions and the single
// proof-of-record entry point.
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

use super::production_count;
use super::production_query_core;
use production_query_core::Question;

pub(crate) const ACCOUNT_A: &'static str = "111111111111";

pub(crate) const ACCOUNT_B: &'static str = "222222222222";

pub(crate) const EAST: &'static str = "us-east-1";

pub(crate) const WEST: &'static str = "us-west-2";

pub(crate) const KIND: &'static str = "AWS::EC2::Instance";

pub(crate) const INSTANCE_KIND_BYTES: [u8; 18] = [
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

pub(crate) const ACCOUNT_A_BYTES: [u8; 12] = [49u8, 49, 49, 49, 49, 49, 49, 49, 49, 49, 49, 49];
pub(crate) const ACCOUNT_B_BYTES: [u8; 12] = [50u8, 50, 50, 50, 50, 50, 50, 50, 50, 50, 50, 50];
pub(crate) const EAST_BYTES: [u8; 9] = [117u8, 115, 45, 101, 97, 115, 116, 45, 49];
pub(crate) const WEST_BYTES: [u8; 9] = [117u8, 115, 45, 119, 101, 115, 116, 45, 50];

// Four real captured account/region/kind identities, not precomputed match
// flags. Every decision uses the production report's match-and-fold step.
#[derive(Clone, Copy)]
pub(crate) enum FixtureScope {
    AEast,
    AWest,
    BEast,
    BWest,
}

pub(crate) open spec fn fixture_scope_spec(
    scope: FixtureScope,
) -> production_query_core::CoverageScope<'static> {
    match scope {
        FixtureScope::AEast => production_query_core::CoverageScope {
            kind: &INSTANCE_KIND_BYTES,
            account: &ACCOUNT_A_BYTES,
            region: &EAST_BYTES,
        },
        FixtureScope::AWest => production_query_core::CoverageScope {
            kind: &INSTANCE_KIND_BYTES,
            account: &ACCOUNT_A_BYTES,
            region: &WEST_BYTES,
        },
        FixtureScope::BEast => production_query_core::CoverageScope {
            kind: &INSTANCE_KIND_BYTES,
            account: &ACCOUNT_B_BYTES,
            region: &EAST_BYTES,
        },
        FixtureScope::BWest => production_query_core::CoverageScope {
            kind: &INSTANCE_KIND_BYTES,
            account: &ACCOUNT_B_BYTES,
            region: &WEST_BYTES,
        },
    }
}

pub(crate) fn fixture_scope(
    scope: FixtureScope,
) -> (result: production_query_core::CoverageScope<'static>)
    ensures
        result.kind@ == fixture_scope_spec(scope).kind@,
        result.account@ == fixture_scope_spec(scope).account@,
        result.region@ == fixture_scope_spec(scope).region@,
{
    match scope {
        FixtureScope::AEast => production_query_core::new_coverage_scope(
            INSTANCE_KIND_BYTES.as_slice(),
            ACCOUNT_A_BYTES.as_slice(),
            EAST_BYTES.as_slice(),
        ),
        FixtureScope::AWest => production_query_core::new_coverage_scope(
            INSTANCE_KIND_BYTES.as_slice(),
            ACCOUNT_A_BYTES.as_slice(),
            WEST_BYTES.as_slice(),
        ),
        FixtureScope::BEast => production_query_core::new_coverage_scope(
            INSTANCE_KIND_BYTES.as_slice(),
            ACCOUNT_B_BYTES.as_slice(),
            EAST_BYTES.as_slice(),
        ),
        FixtureScope::BWest => production_query_core::new_coverage_scope(
            INSTANCE_KIND_BYTES.as_slice(),
            ACCOUNT_B_BYTES.as_slice(),
            WEST_BYTES.as_slice(),
        ),
    }
}

pub(crate) fn fixture_coverage_complete(
    a_east_complete: bool,
    a_west_complete: bool,
    b_east_complete: bool,
    b_west_complete: bool,
    subject_kind: &[u8],
    account: Option<&[u8]>,
    region: Option<&[u8]>,
) -> (result: bool)
    ensures
        result == (
            (production_query_core::coverage_scope_match_spec(
                fixture_scope_spec(FixtureScope::AEast), subject_kind, account, region,
            ) || production_query_core::coverage_scope_match_spec(
                fixture_scope_spec(FixtureScope::AWest), subject_kind, account, region,
            ) || production_query_core::coverage_scope_match_spec(
                fixture_scope_spec(FixtureScope::BEast), subject_kind, account, region,
            ) || production_query_core::coverage_scope_match_spec(
                fixture_scope_spec(FixtureScope::BWest), subject_kind, account, region,
            ))
            && (!production_query_core::coverage_scope_match_spec(
                fixture_scope_spec(FixtureScope::AEast), subject_kind, account, region,
            ) || a_east_complete)
            && (!production_query_core::coverage_scope_match_spec(
                fixture_scope_spec(FixtureScope::AWest), subject_kind, account, region,
            ) || a_west_complete)
            && (!production_query_core::coverage_scope_match_spec(
                fixture_scope_spec(FixtureScope::BEast), subject_kind, account, region,
            ) || b_east_complete)
            && (!production_query_core::coverage_scope_match_spec(
                fixture_scope_spec(FixtureScope::BWest), subject_kind, account, region,
            ) || b_west_complete)
        ),
{
    let a_east = fixture_scope(FixtureScope::AEast);
    let a_west = fixture_scope(FixtureScope::AWest);
    let b_east = fixture_scope(FixtureScope::BEast);
    let b_west = fixture_scope(FixtureScope::BWest);
    let after_a_east = production_query_core::coverage_scope_step_bytes(
        false, true, a_east, subject_kind, account, region, a_east_complete,
    );
    let after_a_west = production_query_core::coverage_scope_step_bytes(
        after_a_east.0, after_a_east.1, a_west, subject_kind, account, region,
        a_west_complete,
    );
    let after_b_east = production_query_core::coverage_scope_step_bytes(
        after_a_west.0, after_a_west.1, b_east, subject_kind, account, region,
        b_east_complete,
    );
    let after_b_west = production_query_core::coverage_scope_step_bytes(
        after_b_east.0, after_b_east.1, b_west, subject_kind, account, region,
        b_west_complete,
    );
    production_query_core::coverage_scope_result(after_b_west.0, after_b_west.1)
}

#[derive(Clone, Copy)]
pub(crate) struct Fixture {
    pub(crate) a1: production_query_core::InventoryRow<'static>,
    pub(crate) a2: production_query_core::InventoryRow<'static>,
    pub(crate) a3: production_query_core::InventoryRow<'static>,
    pub(crate) a4: production_query_core::InventoryRow<'static>,
    pub(crate) a5: production_query_core::InventoryRow<'static>,
    pub(crate) b0: production_query_core::InventoryRow<'static>,
    pub(crate) b1: production_query_core::InventoryRow<'static>,
    pub(crate) b2: production_query_core::InventoryRow<'static>,
}

#[derive(Clone, Copy)]
pub(crate) struct StateKey<'a> {
    pub(crate) account: &'a str,
    pub(crate) region: &'a str,
    pub(crate) state: Option<&'a str>,
}

pub(crate) open spec fn expected_row(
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

pub(crate) open spec fn fixture_expected(fixture: &Fixture) -> bool {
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

pub(crate) open spec fn question_admission_spec(
    row: &production_query_core::InventoryRow<'_>,
    question: Question,
) -> bool {
    row.kind@ == KIND@ && match question {
        Question::ByState => row.state_observed,
        Question::MissingDetails => !row.details_complete,
        _ => true,
    }
}

pub(crate) open spec fn account_expected(candidate: &str) -> i64 {
    if candidate@ == ACCOUNT_A@ {
        5i64
    } else if candidate@ == ACCOUNT_B@ {
        3i64
    } else {
        0i64
    }
}

pub(crate) open spec fn region_expected(candidate: &str) -> i64 {
    if candidate@ == EAST@ {
        5i64
    } else if candidate@ == WEST@ {
        3i64
    } else {
        0i64
    }
}

pub(crate) open spec fn state_expected(key: &StateKey<'_>) -> i64 {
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

pub(crate) fn fixture_row(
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

pub(crate) fn fixture() -> (result: Fixture)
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

pub(crate) fn question_admission(
    row: &production_query_core::InventoryRow<'_>,
    question: Question,
) -> (result: Result<bool, ()>)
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

pub(crate) fn count_projected_row(
    count: i64,
    keys_match: bool,
    admission: Result<bool, ()>,
) -> (result: Result<i64, ()>)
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

pub(crate) fn counted_identifiers(rows: &Fixture, index: usize) -> (result: Result<i64, ()>)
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

pub(crate) fn count_account(rows: &Fixture, candidate: &str) -> (result: Result<i64, ()>)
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

pub(crate) fn count_region(rows: &Fixture, candidate: &str) -> (result: Result<i64, ()>)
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

pub(crate) fn count_state(rows: &Fixture, key: &StateKey<'_>) -> (result: Result<i64, ()>)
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

} // verus!
