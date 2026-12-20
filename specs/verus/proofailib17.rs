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

const KIND: &'static str = "AWS::Backup::BackupVault";

const STATE_STANDARD: &'static str = "BACKUP_VAULT";

const STATE_ISOLATED: &'static str = "LOGICALLY_AIR_GAPPED_BACKUP_VAULT";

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
    standard_a: production_query_core::InventoryRow<'static>,
    isolated_a: production_query_core::InventoryRow<'static>,
    unclassified_a: production_query_core::InventoryRow<'static>,
    standard_b: production_query_core::InventoryRow<'static>,
    unknown_b: production_query_core::InventoryRow<'static>,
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
        fixture.standard_a,
        ACCOUNT_A,
        EAST,
        "vault-a-standard",
        Some(STATE_STANDARD),
        production_query_core::CapturedDetail::Complete,
    ) && expected_row(
        fixture.isolated_a,
        ACCOUNT_A,
        EAST,
        "vault-a-isolated",
        Some(STATE_ISOLATED),
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::Truncated,
        ),
    ) && expected_row(
        fixture.unclassified_a,
        ACCOUNT_A,
        EAST,
        "vault-a-unclassified",
        None,
        production_query_core::CapturedDetail::Complete,
    ) && expected_row(
        fixture.standard_b,
        ACCOUNT_B,
        WEST,
        "vault-b-standard",
        Some(STATE_STANDARD),
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::DecodeFailed,
        ),
    ) && expected_row(
        fixture.unknown_b,
        ACCOUNT_B,
        WEST,
        "vault-b-unknown",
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
        3i64
    } else if candidate@ == ACCOUNT_B@ {
        2i64
    } else {
        0i64
    }
}

spec fn region_expected(candidate: &str) -> i64 {
    if candidate@ == EAST@ {
        3i64
    } else if candidate@ == WEST@ {
        2i64
    } else {
        0i64
    }
}

spec fn state_expected(key: &StateKey<'_>) -> i64 {
    if key.account@ == ACCOUNT_A@ && key.region@ == EAST@
        && production_query_core::optional_text_matches(key.state, Some(STATE_STANDARD)) {
        1i64
    } else if key.account@ == ACCOUNT_A@ && key.region@ == EAST@
        && production_query_core::optional_text_matches(key.state, Some(STATE_ISOLATED)) {
        1i64
    } else if key.account@ == ACCOUNT_B@ && key.region@ == WEST@
        && production_query_core::optional_text_matches(key.state, Some(STATE_STANDARD)) {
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
        standard_a: fixture_row(
            ACCOUNT_A,
            EAST,
            "vault-a-standard",
            Some(STATE_STANDARD),
            production_query_core::CapturedDetail::Complete,
        ),
        isolated_a: fixture_row(
            ACCOUNT_A,
            EAST,
            "vault-a-isolated",
            Some(STATE_ISOLATED),
            production_query_core::CapturedDetail::Missing(
                production_query_core::DetailMissingReason::Truncated,
            ),
        ),
        unclassified_a: fixture_row(
            ACCOUNT_A,
            EAST,
            "vault-a-unclassified",
            None,
            production_query_core::CapturedDetail::Complete,
        ),
        standard_b: fixture_row(
            ACCOUNT_B,
            WEST,
            "vault-b-standard",
            Some(STATE_STANDARD),
            production_query_core::CapturedDetail::Missing(
                production_query_core::DetailMissingReason::DecodeFailed,
            ),
        ),
        unknown_b: fixture_row(
            ACCOUNT_B,
            WEST,
            "vault-b-unknown",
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

fn equality_flag(
    left: production_count::SqlValue<'_>,
    right: production_count::SqlValue<'_>,
) -> (result: Result<production_count::SqlValue<'static>, ()>)
    ensures
        result == match (left, right) {
            (production_count::SqlValue::Null, _) | (_, production_count::SqlValue::Null) => {
                Ok(production_count::SqlValue::Null)
            },
            (
                production_count::SqlValue::Boolean(left_value),
                production_count::SqlValue::Boolean(right_value),
            ) => Ok(production_count::SqlValue::Boolean(left_value == right_value)),
            (
                production_count::SqlValue::Integer(left_value),
                production_count::SqlValue::Integer(right_value),
            ) => Ok(production_count::SqlValue::Boolean(left_value == right_value)),
            (
                production_count::SqlValue::TimestampMillis(left_value),
                production_count::SqlValue::TimestampMillis(right_value),
            ) => Ok(production_count::SqlValue::Boolean(left_value == right_value)),
            (
                production_count::SqlValue::Text(left_value),
                production_count::SqlValue::Text(right_value),
            ) => Ok(production_count::SqlValue::Boolean(left_value@ == right_value@)),
            _ => Err(()),
        },
{
    let actual = production_count::sql_typed_equality(left, right);
    match actual {
        production_count::SqlEquality::Equal => Ok(production_count::SqlValue::Boolean(true)),
        production_count::SqlEquality::NotEqual => Ok(production_count::SqlValue::Boolean(false)),
        production_count::SqlEquality::Null => Ok(production_count::SqlValue::Null),
        production_count::SqlEquality::TypeMismatch => Err(()),
    }
}

fn question_admission(row: &production_query_core::InventoryRow<'_>, question: Question) -> (result:
    Result<bool, ()>)
    ensures
        result == Ok(question_admission_spec(row, question)),
{
    let kind_comparison = equality_flag(
        projected_value(row, Column::Kind),
        production_count::SqlValue::Text(KIND),
    );
    let kind = match kind_comparison {
        Ok(value) => value,
        Err(()) => {
            assert(false);
            return Err(());
        },
    };
    let kind_admission_result = production_count::filter_row_admission(kind);
    let kind_admitted = match kind_admission_result {
        Ok(admitted) => admitted,
        Err(()) => {
            assert(false);
            return Err(());
        },
    };
    let additional_result = match question {
        Question::ByState => equality_flag(
            projected_value(row, Column::StateObserved),
            production_count::SqlValue::Boolean(true),
        ),
        Question::MissingDetails => equality_flag(
            projected_value(row, Column::DetailsComplete),
            production_count::SqlValue::Boolean(false),
        ),
        _ => Ok(production_count::SqlValue::Boolean(true)),
    };
    let additional = match additional_result {
        Ok(value) => value,
        Err(()) => {
            assert(false);
            return Err(());
        },
    };
    let admission_result = production_count::row_for_group(kind_admitted, additional);
    let admitted = match admission_result {
        Ok(admitted) => admitted,
        Err(()) => {
            assert(false);
            return Err(());
        },
    };
    proof! {
        assert(admitted == question_admission_spec(row, question));
    }
    Ok(admitted)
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

fn count_standard(rows: &Fixture, candidate: &str) -> (result: Result<i64, ()>)
    requires
        fixture_expected(rows),
    ensures
        result == Ok(account_expected(candidate)),
{
    let first = count_projected_row(
        0,
        account_key_match(candidate, &rows.standard_a),
        question_admission(&rows.standard_a, Question::CountByAccount),
    )?;
    let second = count_projected_row(
        first,
        account_key_match(candidate, &rows.isolated_a),
        question_admission(&rows.isolated_a, Question::CountByAccount),
    )?;
    let third = count_projected_row(
        second,
        account_key_match(candidate, &rows.unclassified_a),
        question_admission(&rows.unclassified_a, Question::CountByAccount),
    )?;
    let fourth = count_projected_row(
        third,
        account_key_match(candidate, &rows.standard_b),
        question_admission(&rows.standard_b, Question::CountByAccount),
    )?;
    count_projected_row(
        fourth,
        account_key_match(candidate, &rows.unknown_b),
        question_admission(&rows.unknown_b, Question::CountByAccount),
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
        region_key_match(candidate, &rows.standard_a),
        question_admission(&rows.standard_a, Question::CountByRegion),
    )?;
    let second = count_projected_row(
        first,
        region_key_match(candidate, &rows.isolated_a),
        question_admission(&rows.isolated_a, Question::CountByRegion),
    )?;
    let third = count_projected_row(
        second,
        region_key_match(candidate, &rows.unclassified_a),
        question_admission(&rows.unclassified_a, Question::CountByRegion),
    )?;
    let fourth = count_projected_row(
        third,
        region_key_match(candidate, &rows.standard_b),
        question_admission(&rows.standard_b, Question::CountByRegion),
    )?;
    count_projected_row(
        fourth,
        region_key_match(candidate, &rows.unknown_b),
        question_admission(&rows.unknown_b, Question::CountByRegion),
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
        state_key_match(key, &rows.standard_a),
        question_admission(&rows.standard_a, Question::ByState),
    )?;
    let second = count_projected_row(
        first,
        state_key_match(key, &rows.isolated_a),
        question_admission(&rows.isolated_a, Question::ByState),
    )?;
    let third = count_projected_row(
        second,
        state_key_match(key, &rows.unclassified_a),
        question_admission(&rows.unclassified_a, Question::ByState),
    )?;
    let fourth = count_projected_row(
        third,
        state_key_match(key, &rows.standard_b),
        question_admission(&rows.standard_b, Question::ByState),
    )?;
    count_projected_row(
        fourth,
        state_key_match(key, &rows.unknown_b),
        question_admission(&rows.unknown_b, Question::ByState),
    )
}

/// Five fixture rows: standard_a, isolated_a, unclassified_a in account A
/// (us-east-1), standard_b, unknown_b in account B (us-west-2).
fn identifiers_are_the_exact_five_projected_rows() {
    let rows = fixture();
    let standard_a_admitted = question_admission(&rows.standard_a, Question::Identifiers);
    let isolated_a_admitted = question_admission(&rows.isolated_a, Question::Identifiers);
    let unclassified_a_admitted = question_admission(&rows.unclassified_a, Question::Identifiers);
    let standard_b_admitted = question_admission(&rows.standard_b, Question::Identifiers);
    let unknown_b_admitted = question_admission(&rows.unknown_b, Question::Identifiers);
    assert(standard_a_admitted == Ok(true));
    assert(isolated_a_admitted == Ok(true));
    assert(unclassified_a_admitted == Ok(true));
    assert(standard_b_admitted == Ok(true));
    assert(unknown_b_admitted == Ok(true));
    assert(rows.standard_a.account_id@ == ACCOUNT_A@ && rows.standard_a.region@ == EAST@
        && rows.standard_a.resource_id@ == "vault-a-standard"@);
    assert(rows.isolated_a.account_id@ == ACCOUNT_A@ && rows.isolated_a.region@ == EAST@
        && rows.isolated_a.resource_id@ == "vault-a-isolated"@);
    assert(rows.unclassified_a.account_id@ == ACCOUNT_A@ && rows.unclassified_a.region@ == EAST@
        && rows.unclassified_a.resource_id@ == "vault-a-unclassified"@);
    assert(rows.standard_b.account_id@ == ACCOUNT_B@ && rows.standard_b.region@ == WEST@
        && rows.standard_b.resource_id@ == "vault-b-standard"@);
    assert(rows.unknown_b.account_id@ == ACCOUNT_B@ && rows.unknown_b.region@ == WEST@
        && rows.unknown_b.resource_id@ == "vault-b-unknown"@);
}

fn account_and_region_counts_come_from_projected_membership() {
    let rows = fixture();
    let account_a = count_standard(&rows, ACCOUNT_A);
    let account_b = count_standard(&rows, ACCOUNT_B);
    let account_missing = count_standard(&rows, "333333333333");
    let region_east = count_region(&rows, EAST);
    let region_west = count_region(&rows, WEST);
    let region_missing = count_region(&rows, "eu-west-1");
    assert(account_a == Ok(3i64));
    assert(account_b == Ok(2i64));
    assert(account_missing == Ok(0i64));
    assert(region_east == Ok(3i64));
    assert(region_west == Ok(2i64));
    assert(region_missing == Ok(0i64));
}

fn state_counts_exclude_unobserved_vault_types() {
    let rows = fixture();
    let standard = StateKey { account: ACCOUNT_A, region: EAST, state: Some(STATE_STANDARD) };
    let isolated = StateKey { account: ACCOUNT_A, region: EAST, state: Some(STATE_ISOLATED) };
    let observed_null = StateKey { account: ACCOUNT_B, region: WEST, state: None };
    let wrong_account_null = StateKey { account: ACCOUNT_A, region: WEST, state: None };
    let standard_count = count_state(&rows, &standard);
    let isolated_count = count_state(&rows, &isolated);
    let observed_null_count = count_state(&rows, &observed_null);
    let wrong_account_count = count_state(&rows, &wrong_account_null);
    assert(standard_count == Ok(1i64));
    assert(isolated_count == Ok(1i64));
    assert(observed_null_count == Ok(0i64));
    assert(wrong_account_count == Ok(0i64));
    assert(rows.unclassified_a.state.is_none() && !rows.unclassified_a.state_observed);
    assert(rows.unknown_b.state.is_none() && !rows.unknown_b.state_observed);
}

fn missing_details_are_the_exact_three_projected_rows() {
    let rows = fixture();
    let standard_a_missing = question_admission(&rows.standard_a, Question::MissingDetails);
    let isolated_a_missing = question_admission(&rows.isolated_a, Question::MissingDetails);
    let unclassified_a_missing = question_admission(&rows.unclassified_a, Question::MissingDetails);
    let standard_b_missing = question_admission(&rows.standard_b, Question::MissingDetails);
    let unknown_b_missing = question_admission(&rows.unknown_b, Question::MissingDetails);
    assert(standard_a_missing == Ok(false));
    assert(isolated_a_missing == Ok(true));
    assert(unclassified_a_missing == Ok(false));
    assert(standard_b_missing == Ok(true));
    assert(unknown_b_missing == Ok(true));
    assert(rows.isolated_a.account_id@ == ACCOUNT_A@ && rows.isolated_a.region@ == EAST@
        && rows.isolated_a.resource_id@ == "vault-a-isolated"@
        && production_query_core::optional_text_matches(
        rows.isolated_a.detail_missing_reason,
        Some("truncated"),
    ));
    assert(rows.standard_b.account_id@ == ACCOUNT_B@ && rows.standard_b.region@ == WEST@
        && rows.standard_b.resource_id@ == "vault-b-standard"@
        && production_query_core::optional_text_matches(
        rows.standard_b.detail_missing_reason,
        Some("decode_failed"),
    ));
    assert(rows.unknown_b.account_id@ == ACCOUNT_B@ && rows.unknown_b.region@ == WEST@
        && rows.unknown_b.resource_id@ == "vault-b-unknown"@
        && production_query_core::optional_text_matches(
        rows.unknown_b.detail_missing_reason,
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
    let kind = [
        65u8,
        87,
        83,
        58,
        58,
        66,
        97,
        99,
        107,
        117,
        112,
        58,
        58,
        66,
        97,
        99,
        107,
        117,
        112,
        86,
        97,
        117,
        108,
        116,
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
    let a1_published = production_query_core::published_row(filtered_a, Some(rows.standard_a));
    let a2_published = production_query_core::published_row(filtered_a, Some(rows.isolated_a));
    let b1_published = production_query_core::published_row(filtered_b, Some(rows.standard_b));
    let b2_published = production_query_core::published_row(filtered_b, Some(rows.unknown_b));
    assert(a1_published.is_none());
    assert(a2_published.is_none());
    assert(match b1_published {
        Some(row) => expected_row(
            row,
            ACCOUNT_B,
            WEST,
            "vault-b-standard",
            Some(STATE_STANDARD),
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
            "vault-b-unknown",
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
    let suppressed = production_query_core::published_row(false, Some(rows.standard_a));
    let published = production_query_core::published_row(true, Some(rows.standard_a));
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
