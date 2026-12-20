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

const KIND: &'static str = "AWS::EKS::Cluster";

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
        false,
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
        "cluster-a1",
        Some("ACTIVE"),
        production_query_core::CapturedDetail::Complete,
    ) && expected_row(
        fixture.a2,
        ACCOUNT_A,
        EAST,
        "cluster-a2",
        Some("CREATING"),
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::Truncated,
        ),
    ) && expected_row(
        fixture.b1,
        ACCOUNT_B,
        WEST,
        "cluster-b1",
        Some("ACTIVE"),
        production_query_core::CapturedDetail::Complete,
    ) && expected_row(
        fixture.b2,
        ACCOUNT_B,
        WEST,
        "cluster-b2",
        Some("FAILED"),
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::DecodeFailed,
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
        && production_query_core::optional_text_matches(key.state, Some("ACTIVE")) {
        1i64
    } else if key.account@ == ACCOUNT_A@ && key.region@ == EAST@
        && production_query_core::optional_text_matches(key.state, Some("CREATING")) {
        1i64
    } else if key.account@ == ACCOUNT_B@ && key.region@ == WEST@
        && production_query_core::optional_text_matches(key.state, Some("ACTIVE")) {
        1i64
    } else if key.account@ == ACCOUNT_B@ && key.region@ == WEST@
        && production_query_core::optional_text_matches(key.state, Some("FAILED")) {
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
        a1: fixture_row(
            ACCOUNT_A,
            EAST,
            "cluster-a1",
            Some("ACTIVE"),
            production_query_core::CapturedDetail::Complete,
        ),
        a2: fixture_row(
            ACCOUNT_A,
            EAST,
            "cluster-a2",
            Some("CREATING"),
            production_query_core::CapturedDetail::Missing(
                production_query_core::DetailMissingReason::Truncated,
            ),
        ),
        b1: fixture_row(
            ACCOUNT_B,
            WEST,
            "cluster-b1",
            Some("ACTIVE"),
            production_query_core::CapturedDetail::Complete,
        ),
        b2: fixture_row(
            ACCOUNT_B,
            WEST,
            "cluster-b2",
            Some("FAILED"),
            production_query_core::CapturedDetail::Missing(
                production_query_core::DetailMissingReason::DecodeFailed,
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
        == "cluster-a1"@ && production_query_core::optional_text_matches(
        rows.a1.state,
        Some("ACTIVE"),
    ) && rows.a1.state_observed);
    assert(rows.a2.account_id@ == ACCOUNT_A@ && rows.a2.region@ == EAST@ && rows.a2.resource_id@
        == "cluster-a2"@ && production_query_core::optional_text_matches(
        rows.a2.state,
        Some("CREATING"),
    ) && !rows.a2.details_complete);
    assert(rows.b1.account_id@ == ACCOUNT_B@ && rows.b1.region@ == WEST@ && rows.b1.resource_id@
        == "cluster-b1"@ && production_query_core::optional_text_matches(
        rows.b1.state,
        Some("ACTIVE"),
    ));
    assert(rows.b2.account_id@ == ACCOUNT_B@ && rows.b2.region@ == WEST@ && rows.b2.resource_id@
        == "cluster-b2"@ && production_query_core::optional_text_matches(
        rows.b2.state,
        Some("FAILED"),
    ) && !rows.b2.details_complete);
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

fn state_counts_exclude_unobserved_without_merging_null_identities() {
    let rows = fixture();
    let active_a = StateKey { account: ACCOUNT_A, region: EAST, state: Some("ACTIVE") };
    let creating_a = StateKey { account: ACCOUNT_A, region: EAST, state: Some("CREATING") };
    let active_b = StateKey { account: ACCOUNT_B, region: WEST, state: Some("ACTIVE") };
    let failed_b = StateKey { account: ACCOUNT_B, region: WEST, state: Some("FAILED") };
    let absent_null = StateKey { account: ACCOUNT_B, region: WEST, state: None };
    let wrong_account = StateKey { account: ACCOUNT_A, region: WEST, state: Some("ACTIVE") };
    let active_a_count = count_state(&rows, &active_a);
    let creating_a_count = count_state(&rows, &creating_a);
    let active_b_count = count_state(&rows, &active_b);
    let failed_b_count = count_state(&rows, &failed_b);
    let absent_count = count_state(&rows, &absent_null);
    let wrong_account_count = count_state(&rows, &wrong_account);
    assert(active_a_count == Ok(1i64));
    assert(creating_a_count == Ok(1i64));
    assert(active_b_count == Ok(1i64));
    assert(failed_b_count == Ok(1i64));
    assert(absent_count == Ok(0i64));
    assert(wrong_account_count == Ok(0i64));
    let b2_failed = match rows.b2.state {
        Some(state) => {
            proof! {
                assert(state@ == "FAILED"@);
            }
            true
        },
        None => false,
    };
    assert(b2_failed && rows.b2.state_observed);
}

fn absent_cluster_status_is_unobserved_and_stays_out_of_state_groups() {
    let absent_a = fixture_row(
        ACCOUNT_A,
        EAST,
        "cluster-a0",
        None,
        production_query_core::CapturedDetail::Complete,
    );
    let present = fixture_row(
        ACCOUNT_B,
        WEST,
        "cluster-b1",
        Some("ACTIVE"),
        production_query_core::CapturedDetail::Complete,
    );
    assert(absent_a.state.is_none());
    assert(!absent_a.state_observed);
    assert(production_query_core::text_state_observed_spec(None, true, false) == false);
    let absent_key = StateKey { account: ACCOUNT_A, region: EAST, state: None };
    let present_key = StateKey { account: ACCOUNT_A, region: EAST, state: Some("ACTIVE") };
    let absent_first = count_projected_row(
        0,
        state_key_match(&absent_key, &absent_a),
        question_admission(&absent_a, Question::ByState),
    );
    let absent_second = match absent_first {
        Ok(count) => count_projected_row(
            count,
            state_key_match(&absent_key, &absent_a),
            question_admission(&absent_a, Question::ByState),
        ),
        Err(()) => Err(()),
    };
    let absent_third = match absent_second {
        Ok(count) => count_projected_row(
            count,
            state_key_match(&absent_key, &present),
            question_admission(&present, Question::ByState),
        ),
        Err(()) => Err(()),
    };
    let absent_count = match absent_third {
        Ok(count) => count_projected_row(
            count,
            state_key_match(&absent_key, &present),
            question_admission(&present, Question::ByState),
        ),
        Err(()) => Err(()),
    };
    assert(absent_a.state.is_none());
    let absent_match = state_key_match(&present_key, &absent_a);
    let absent_admission = question_admission(&absent_a, Question::ByState);
    assert(absent_a.state.is_none());
    assert(!absent_a.state_observed);
    let matching = fixture_row(
        ACCOUNT_A,
        EAST,
        "cluster-a3",
        Some("ACTIVE"),
        production_query_core::CapturedDetail::Complete,
    );
    let present_match = state_key_match(&present_key, &matching);
    assert(matching.account_id@ == ACCOUNT_A@ && matching.region@ == EAST@);
    assert(production_query_core::optional_text_matches(matching.state, Some("ACTIVE")));
    assert(matching.state_observed);
    assert(present_match == true);
    let present_admission = question_admission(&matching, Question::ByState);
    assert(absent_admission == Ok(false));
    assert(present_admission == Ok(true));
    let present_first = count_projected_row(0, absent_match, absent_admission);
    let present_second = match present_first {
        Ok(next) => count_projected_row(next, present_match, present_admission),
        Err(()) => Err(()),
    };
    assert(present_first == Ok(0i64));
    assert(present_second == Ok(1i64));
}

fn absent_status_recovery_restores_the_observed_group() {
    let recovered = fixture_row(
        ACCOUNT_A,
        EAST,
        "cluster-a0",
        Some("ACTIVE"),
        production_query_core::CapturedDetail::Complete,
    );
    let present = fixture_row(
        ACCOUNT_B,
        WEST,
        "cluster-b1",
        Some("ACTIVE"),
        production_query_core::CapturedDetail::Complete,
    );
    assert(recovered.state_observed);
    let recovered_active = match recovered.state {
        Some(state) => {
            proof! {
                assert(state@ == "ACTIVE"@);
            }
            true
        },
        None => false,
    };
    assert(recovered_active);
    let recovered_key = StateKey { account: ACCOUNT_A, region: EAST, state: Some("ACTIVE") };
    let first = count_projected_row(
        0,
        state_key_match(&recovered_key, &recovered),
        question_admission(&recovered, Question::ByState),
    );
    let second = match first {
        Ok(count) => count_projected_row(
            count,
            state_key_match(&recovered_key, &recovered),
            question_admission(&recovered, Question::ByState),
        ),
        Err(()) => Err(()),
    };
    let third = match second {
        Ok(count) => count_projected_row(
            count,
            state_key_match(&recovered_key, &present),
            question_admission(&present, Question::ByState),
        ),
        Err(()) => Err(()),
    };
    let recovered_count = match third {
        Ok(count) => count_projected_row(
            count,
            state_key_match(&recovered_key, &present),
            question_admission(&present, Question::ByState),
        ),
        Err(()) => Err(()),
    };
    assert(recovered_count == Ok(2i64));
}

fn missing_details_are_the_exact_two_projected_rows() {
    let rows = fixture();
    let a1_missing = question_admission(&rows.a1, Question::MissingDetails);
    let a2_missing = question_admission(&rows.a2, Question::MissingDetails);
    let b1_missing = question_admission(&rows.b1, Question::MissingDetails);
    let b2_missing = question_admission(&rows.b2, Question::MissingDetails);
    assert(a1_missing == Ok(false));
    assert(a2_missing == Ok(true));
    assert(b1_missing == Ok(false));
    assert(b2_missing == Ok(true));
    assert(rows.a2.account_id@ == ACCOUNT_A@ && rows.a2.region@ == EAST@ && rows.a2.resource_id@
        == "cluster-a2"@ && production_query_core::optional_text_matches(
        rows.a2.detail_missing_reason,
        Some("truncated"),
    ));
    assert(rows.b2.account_id@ == ACCOUNT_B@ && rows.b2.region@ == WEST@ && rows.b2.resource_id@
        == "cluster-b2"@ && production_query_core::optional_text_matches(
        rows.b2.detail_missing_reason,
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
    let invalid_group_value_rejected = match text_count {
        Ok(_) => false,
        Err(()) => true,
    };
    assert(member_overflow_rejected);
    assert(invalid_admission_rejected);
    assert(null_count == Ok(7));
    assert(invalid_group_value_rejected);
}

fn coverage_scope_flags() -> (result: (bool, bool, bool, bool, bool, bool))
    ensures
        result == (true, true, true, false, false, true),
{
    let kind = [65u8, 87, 83, 58, 58, 69, 75, 83, 58, 58, 67, 108, 117, 115, 116, 101, 114];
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
    let b1_published = production_query_core::published_row(filtered_b, Some(rows.b1));
    assert(a1_published.is_none());
    assert(match b1_published {
        Some(row) => expected_row(
            row,
            ACCOUNT_B,
            WEST,
            "cluster-b1",
            Some("ACTIVE"),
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
}

fn main() {
    let rows = fixture();
    identifiers_are_the_exact_four_projected_rows();
    account_and_region_counts_come_from_projected_membership();
    state_counts_exclude_unobserved_without_merging_null_identities();
    absent_cluster_status_is_unobserved_and_stays_out_of_state_groups();
    absent_status_recovery_restores_the_observed_group();
    missing_details_are_the_exact_two_projected_rows();
    grouped_count_preserves_nonmembers_and_rejects_overflow();
    removed_account_scope_rejects_without_cross_account_recovery();
    identity_repeat_classification_preserves_dedup_actions();
    unsafe_projection_publishes_no_row_and_safe_projection_publishes_the_fixture();
}

} // verus!
