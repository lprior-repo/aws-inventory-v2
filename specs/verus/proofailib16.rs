#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/query/q03/decision.rs"]
mod production_count;
#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod production_query_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

use production_query_core::Question;

#[cfg(inventory_verus)]
verus! {

exec fn production_native_kind_equality(
    native_kind: &[u8],
    expected_kind: &[u8],
) -> (equal: bool)
    ensures equal == (native_kind@ == expected_kind@),
{
    production_query_core::native_kind_equality(native_kind, expected_kind)
}

exec fn production_scope_step_bytes<'a>(
    has_matching_scope: bool,
    all_matching_complete: bool,
    scope: production_query_core::CoverageScope<'a>,
    subject_kind: &[u8],
    account: Option<&[u8]>,
    region: Option<&[u8]>,
    scope_complete: bool,
) -> (result: (bool, bool))
    ensures
        result.0 == (has_matching_scope || production_query_core::coverage_scope_match_spec(
            scope, subject_kind, account, region,
        )),
        result.1 == (all_matching_complete && (!production_query_core::coverage_scope_match_spec(
            scope, subject_kind, account, region,
        ) || scope_complete)),
{
    production_query_core::coverage_scope_step_bytes(
        has_matching_scope, all_matching_complete, scope, subject_kind, account, region,
        scope_complete,
    )
}

exec fn production_scope_result(has_matching_scope: bool, all_matching_complete: bool)
    -> (accepted: bool)
    ensures accepted == (has_matching_scope && all_matching_complete),
{
    production_query_core::coverage_scope_result(has_matching_scope, all_matching_complete)
}

const ACCOUNT_A: &'static str = "111111111111";

const ACCOUNT_B: &'static str = "222222222222";

const EAST: &'static str = "us-east-1";

const WEST: &'static str = "us-west-2";

const KIND: &'static str = "AWS::Logs::LogGroup";

const STANDARD: &'static str = "STANDARD";

const INFREQUENT_ACCESS: &'static str = "INFREQUENT_ACCESS";

const DELIVERY: &'static str = "DELIVERY";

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
    api: production_query_core::InventoryRow<'static>,
    worker: production_query_core::InventoryRow<'static>,
    audit: production_query_core::InventoryRow<'static>,
    metrics: production_query_core::InventoryRow<'static>,
    unknown: production_query_core::InventoryRow<'static>,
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
        fixture.api,
        ACCOUNT_A,
        EAST,
        "lg-api",
        Some(STANDARD),
        production_query_core::CapturedDetail::Complete,
    ) && expected_row(
        fixture.worker,
        ACCOUNT_A,
        EAST,
        "lg-worker",
        Some(INFREQUENT_ACCESS),
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::Truncated,
        ),
    ) && expected_row(
        fixture.audit,
        ACCOUNT_B,
        WEST,
        "lg-audit",
        Some(DELIVERY),
        production_query_core::CapturedDetail::Missing(
            production_query_core::DetailMissingReason::DecodeFailed,
        ),
    ) && expected_row(
        fixture.metrics,
        ACCOUNT_B,
        WEST,
        "lg-metrics",
        Some(STANDARD),
        production_query_core::CapturedDetail::Complete,
    ) && expected_row(
        fixture.unknown,
        ACCOUNT_B,
        WEST,
        "lg-unknown-class",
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
        && production_query_core::optional_text_matches(key.state, Some(STANDARD)) {
        1i64
    } else if key.account@ == ACCOUNT_A@ && key.region@ == EAST@
        && production_query_core::optional_text_matches(key.state, Some(INFREQUENT_ACCESS)) {
        1i64
    } else if key.account@ == ACCOUNT_B@ && key.region@ == WEST@
        && production_query_core::optional_text_matches(key.state, Some(DELIVERY)) {
        1i64
    } else if key.account@ == ACCOUNT_B@ && key.region@ == WEST@
        && production_query_core::optional_text_matches(key.state, Some(STANDARD)) {
        1i64
    } else {
        0i64
    }
}

spec fn missing_expected(candidate: &str) -> i64 {
    if candidate@ == ACCOUNT_A@ {
        1i64
    } else if candidate@ == ACCOUNT_B@ {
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
        api: fixture_row(
            ACCOUNT_A,
            EAST,
            "lg-api",
            Some(STANDARD),
            production_query_core::CapturedDetail::Complete,
        ),
        worker: fixture_row(
            ACCOUNT_A,
            EAST,
            "lg-worker",
            Some(INFREQUENT_ACCESS),
            production_query_core::CapturedDetail::Missing(
                production_query_core::DetailMissingReason::Truncated,
            ),
        ),
        audit: fixture_row(
            ACCOUNT_B,
            WEST,
            "lg-audit",
            Some(DELIVERY),
            production_query_core::CapturedDetail::Missing(
                production_query_core::DetailMissingReason::DecodeFailed,
            ),
        ),
        metrics: fixture_row(
            ACCOUNT_B,
            WEST,
            "lg-metrics",
            Some(STANDARD),
            production_query_core::CapturedDetail::Complete,
        ),
        unknown: fixture_row(
            ACCOUNT_B,
            WEST,
            "lg-unknown-class",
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
        account_key_match(candidate, &rows.api),
        question_admission(&rows.api, Question::CountByAccount),
    )?;
    let second = count_projected_row(
        first,
        account_key_match(candidate, &rows.worker),
        question_admission(&rows.worker, Question::CountByAccount),
    )?;
    let third = count_projected_row(
        second,
        account_key_match(candidate, &rows.audit),
        question_admission(&rows.audit, Question::CountByAccount),
    )?;
    let fourth = count_projected_row(
        third,
        account_key_match(candidate, &rows.metrics),
        question_admission(&rows.metrics, Question::CountByAccount),
    )?;
    count_projected_row(
        fourth,
        account_key_match(candidate, &rows.unknown),
        question_admission(&rows.unknown, Question::CountByAccount),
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
        region_key_match(candidate, &rows.api),
        question_admission(&rows.api, Question::CountByRegion),
    )?;
    let second = count_projected_row(
        first,
        region_key_match(candidate, &rows.worker),
        question_admission(&rows.worker, Question::CountByRegion),
    )?;
    let third = count_projected_row(
        second,
        region_key_match(candidate, &rows.audit),
        question_admission(&rows.audit, Question::CountByRegion),
    )?;
    let fourth = count_projected_row(
        third,
        region_key_match(candidate, &rows.metrics),
        question_admission(&rows.metrics, Question::CountByRegion),
    )?;
    count_projected_row(
        fourth,
        region_key_match(candidate, &rows.unknown),
        question_admission(&rows.unknown, Question::CountByRegion),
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
        state_key_match(key, &rows.api),
        question_admission(&rows.api, Question::ByState),
    )?;
    let second = count_projected_row(
        first,
        state_key_match(key, &rows.worker),
        question_admission(&rows.worker, Question::ByState),
    )?;
    let third = count_projected_row(
        second,
        state_key_match(key, &rows.audit),
        question_admission(&rows.audit, Question::ByState),
    )?;
    let fourth = count_projected_row(
        third,
        state_key_match(key, &rows.metrics),
        question_admission(&rows.metrics, Question::ByState),
    )?;
    count_projected_row(
        fourth,
        state_key_match(key, &rows.unknown),
        question_admission(&rows.unknown, Question::ByState),
    )
}

fn count_missing(rows: &Fixture, candidate: &str) -> (result: Result<i64, ()>)
    requires
        fixture_expected(rows),
    ensures
        result == Ok(missing_expected(candidate)),
{
    let first = count_projected_row(
        0,
        account_key_match(candidate, &rows.api),
        question_admission(&rows.api, Question::MissingDetails),
    )?;
    let second = count_projected_row(
        first,
        account_key_match(candidate, &rows.worker),
        question_admission(&rows.worker, Question::MissingDetails),
    )?;
    let third = count_projected_row(
        second,
        account_key_match(candidate, &rows.audit),
        question_admission(&rows.audit, Question::MissingDetails),
    )?;
    let fourth = count_projected_row(
        third,
        account_key_match(candidate, &rows.metrics),
        question_admission(&rows.metrics, Question::MissingDetails),
    )?;
    count_projected_row(
        fourth,
        account_key_match(candidate, &rows.unknown),
        question_admission(&rows.unknown, Question::MissingDetails),
    )
}

fn identifiers_are_the_exact_five_projected_rows() {
    let rows = fixture();
    let api_admitted = question_admission(&rows.api, Question::Identifiers);
    let worker_admitted = question_admission(&rows.worker, Question::Identifiers);
    let audit_admitted = question_admission(&rows.audit, Question::Identifiers);
    let metrics_admitted = question_admission(&rows.metrics, Question::Identifiers);
    let unknown_admitted = question_admission(&rows.unknown, Question::Identifiers);
    assert(api_admitted == Ok(true));
    assert(worker_admitted == Ok(true));
    assert(audit_admitted == Ok(true));
    assert(metrics_admitted == Ok(true));
    assert(unknown_admitted == Ok(true));
    assert(rows.api.account_id@ == ACCOUNT_A@ && rows.api.region@ == EAST@ && rows.api.resource_id@
        == "lg-api"@);
    assert(rows.worker.account_id@ == ACCOUNT_A@ && rows.worker.region@ == EAST@
        && rows.worker.resource_id@ == "lg-worker"@);
    assert(rows.audit.account_id@ == ACCOUNT_B@ && rows.audit.region@ == WEST@
        && rows.audit.resource_id@ == "lg-audit"@);
    assert(rows.metrics.account_id@ == ACCOUNT_B@ && rows.metrics.region@ == WEST@
        && rows.metrics.resource_id@ == "lg-metrics"@);
    assert(rows.unknown.account_id@ == ACCOUNT_B@ && rows.unknown.region@ == WEST@
        && rows.unknown.resource_id@ == "lg-unknown-class"@);
}

fn count_results_are_the_exact_two_account_and_two_region_groups() {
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

fn state_groups_exclude_unobserved_class_and_keeps_the_four_observed_classes() {
    let rows = fixture();
    let standard_a = StateKey { account: ACCOUNT_A, region: EAST, state: Some(STANDARD) };
    let infrequent_a = StateKey {
        account: ACCOUNT_A,
        region: EAST,
        state: Some(INFREQUENT_ACCESS),
    };
    let delivery_b = StateKey { account: ACCOUNT_B, region: WEST, state: Some(DELIVERY) };
    let standard_b = StateKey { account: ACCOUNT_B, region: WEST, state: Some(STANDARD) };
    let unobserved_null = StateKey { account: ACCOUNT_B, region: WEST, state: None };
    let wrong_account = StateKey { account: ACCOUNT_A, region: WEST, state: Some(STANDARD) };
    let standard_a_count = count_state(&rows, &standard_a);
    let infrequent_a_count = count_state(&rows, &infrequent_a);
    let delivery_b_count = count_state(&rows, &delivery_b);
    let standard_b_count = count_state(&rows, &standard_b);
    let unobserved_count = count_state(&rows, &unobserved_null);
    let wrong_account_count = count_state(&rows, &wrong_account);
    let unknown_by_state = question_admission(&rows.unknown, Question::ByState);
    let audit_by_state = question_admission(&rows.audit, Question::ByState);
    assert(standard_a_count == Ok(1i64));
    assert(infrequent_a_count == Ok(1i64));
    assert(delivery_b_count == Ok(1i64));
    assert(standard_b_count == Ok(1i64));
    assert(unobserved_count == Ok(0i64));
    assert(wrong_account_count == Ok(0i64));
    assert(unknown_by_state == Ok(false));
    assert(audit_by_state == Ok(true));
    assert(rows.unknown.state.is_none() && !rows.unknown.state_observed);
}

fn missing_details_are_the_exact_three_projected_rows() {
    let rows = fixture();
    let api_missing = question_admission(&rows.api, Question::MissingDetails);
    let worker_missing = question_admission(&rows.worker, Question::MissingDetails);
    let audit_missing = question_admission(&rows.audit, Question::MissingDetails);
    let metrics_missing = question_admission(&rows.metrics, Question::MissingDetails);
    let unknown_missing = question_admission(&rows.unknown, Question::MissingDetails);
    let account_a = count_missing(&rows, ACCOUNT_A);
    let account_b = count_missing(&rows, ACCOUNT_B);
    let account_missing = count_missing(&rows, "333333333333");
    assert(api_missing == Ok(false));
    assert(worker_missing == Ok(true));
    assert(audit_missing == Ok(true));
    assert(metrics_missing == Ok(false));
    assert(unknown_missing == Ok(true));
    assert(account_a == Ok(1i64));
    assert(account_b == Ok(2i64));
    assert(account_missing == Ok(0i64));
    assert(rows.worker.account_id@ == ACCOUNT_A@ && rows.worker.region@ == EAST@
        && rows.worker.resource_id@ == "lg-worker"@ && production_query_core::optional_text_matches(
        rows.worker.detail_missing_reason,
        Some("truncated"),
    ));
    assert(rows.audit.account_id@ == ACCOUNT_B@ && rows.audit.region@ == WEST@
        && rows.audit.resource_id@ == "lg-audit"@ && production_query_core::optional_text_matches(
        rows.audit.detail_missing_reason,
        Some("decode_failed"),
    ));
    assert(rows.unknown.account_id@ == ACCOUNT_B@ && rows.unknown.region@ == WEST@
        && rows.unknown.resource_id@ == "lg-unknown-class"@
        && production_query_core::optional_text_matches(
        rows.unknown.detail_missing_reason,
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

fn typed_refusals_fail_closed() {
    let null_admitted = production_count::filter_row_admission(production_count::SqlValue::Null);
    let integer_admitted = production_count::filter_row_admission(
        production_count::SqlValue::Integer(1),
    );
    let mismatched_equality = production_count::sql_typed_equality(
        production_count::SqlValue::Text(ACCOUNT_A),
        production_count::SqlValue::Integer(1),
    );
    let null_equality = production_count::sql_typed_equality(
        production_count::SqlValue::Null,
        production_count::SqlValue::Null,
    );
    assert(null_admitted == Ok(false));
    assert(integer_admitted == Err(()));
    assert(mismatched_equality == production_count::SqlEquality::TypeMismatch);
    assert(null_equality == production_count::SqlEquality::Null);
}

fn coverage_scope_flags() -> (result: (bool, bool, bool, bool, bool, bool))
    ensures
        result.0 && result.1 && result.2 && !result.3 && !result.4 && result.5,
{
    let kind = [
        65u8,
        87,
        83,
        58,
        58,
        76,
        111,
        103,
        115,
        58,
        58,
        76,
        111,
        103,
        71,
        114,
        111,
        117,
        112,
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
        flags.0 && flags.1 && flags.2 && !flags.3 && !flags.4 && flags.5,
    ensures
        !result.0 && !result.1 && result.2,
{
    let (a_unfiltered, b_unfiltered, a_for_a, b_for_a, a_for_b, b_for_b) = flags;
    let after_a = production_query_core::coverage_scope_step(false, true, a_unfiltered, false);
    let after_b = production_query_core::coverage_scope_step(
        after_a.0,
        after_a.1,
        b_unfiltered,
        true,
    );
    let unfiltered = production_scope_result(after_b.0, after_b.1);
    let after_a_filter = production_query_core::coverage_scope_step(false, true, a_for_a, false);
    let after_b_filter = production_query_core::coverage_scope_step(
        after_a_filter.0,
        after_a_filter.1,
        b_for_a,
        true,
    );
    let filtered_a = production_scope_result(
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
    let filtered_b = production_scope_result(
        after_b_recovered.0,
        after_b_recovered.1,
    );
    (unfiltered, filtered_a, filtered_b)
}

fn removed_account_scope_rejects_without_cross_account_or_stale_publication() {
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
    let api_published = production_query_core::published_row(filtered_a, Some(rows.api));
    let worker_published = production_query_core::published_row(filtered_a, Some(rows.worker));
    let audit_published = production_query_core::published_row(filtered_b, Some(rows.audit));
    let metrics_published = production_query_core::published_row(filtered_b, Some(rows.metrics));
    let unknown_published = production_query_core::published_row(filtered_b, Some(rows.unknown));
    assert(api_published.is_none());
    assert(worker_published.is_none());
    assert(match audit_published {
        Some(row) => expected_row(
            row,
            ACCOUNT_B,
            WEST,
            "lg-audit",
            Some(DELIVERY),
            production_query_core::CapturedDetail::Missing(
                production_query_core::DetailMissingReason::DecodeFailed,
            ),
        ),
        None => false,
    });
    assert(match metrics_published {
        Some(row) => expected_row(
            row,
            ACCOUNT_B,
            WEST,
            "lg-metrics",
            Some(STANDARD),
            production_query_core::CapturedDetail::Complete,
        ),
        None => false,
    });
    assert(match unknown_published {
        Some(row) => expected_row(
            row,
            ACCOUNT_B,
            WEST,
            "lg-unknown-class",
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
    let suppressed = production_query_core::published_row(false, Some(rows.api));
    let published = production_query_core::published_row(true, Some(rows.api));
    assert(suppressed.is_none());
    assert(published.is_some());
    let coverage_unsafe = production_query_core::projection_is_safe(true, true, false, true, true);
    let coverage_safe = production_query_core::projection_is_safe(true, true, true, true, true);
    assert(!coverage_unsafe);
    assert(coverage_safe);
}

exec fn log_group_kind_binding() {
    let log_group = [65u8, 87, 83, 58, 58, 76, 111, 103, 115, 58, 58, 76, 111, 103, 71, 114, 111, 117, 112];
    let other_kind = [65u8, 87, 83, 58, 58, 69, 67, 50, 58, 58, 73, 110, 115, 116, 97, 110, 99, 101];
    assert(production_query_core::LOG_GROUP_CATALOG_KIND == "AWS::Logs::LogGroup");
    assert(production_query_core::EC2_INSTANCE_CATALOG_KIND == "AWS::EC2::Instance");
    let same_kind = production_query_core::native_kind_equality(&log_group, &log_group);
    let other_kind_matches = production_query_core::native_kind_equality(&other_kind, &log_group);
    assert(same_kind);
    assert(!other_kind_matches);
}

fn log_group_question_ids() {
    let pack = production_query_core::LOG_GROUP_PACK_NUMBER as u32;
    assert(pack == 16);
    let identifiers = production_query_core::Question::Identifiers.ordinal();
    let count_by_account = production_query_core::Question::CountByAccount.ordinal();
    let count_by_region = production_query_core::Question::CountByRegion.ordinal();
    let by_state = production_query_core::Question::ByState.ordinal();
    let missing_details = production_query_core::Question::MissingDetails.ordinal();
    assert(identifiers == 1);
    assert(count_by_account == 2);
    assert(count_by_region == 3);
    assert(by_state == 4);
    assert(missing_details == 5);
    assert(pack * 10 + identifiers == 161);
    assert(pack * 10 + count_by_account == 162);
    assert(pack * 10 + count_by_region == 163);
    assert(pack * 10 + by_state == 164);
    assert(pack * 10 + missing_details == 165);
}

exec fn adverse_scope_is_never_admitted() {
    let kind = [65u8, 87, 83, 58, 58, 76, 111, 103, 115, 58, 58, 76, 111, 103, 71, 114, 111, 117, 112];
    let account_a = [49u8; 12];
    let account_b = [50u8; 12];
    let east = [117u8, 115, 45, 101, 97, 115, 116, 45, 49];
    let west = [117u8, 115, 45, 119, 101, 115, 116, 45, 50];
    let a = production_query_core::new_coverage_scope(&kind, &account_a, &east);
    let b = production_query_core::new_coverage_scope(&kind, &account_b, &west);

    let a_all = production_scope_step_bytes(
        false, true, a, &kind, None, None, true,
    );
    let b_all = production_scope_step_bytes(
        a_all.0, a_all.1, b, &kind, None, None, false,
    );
    let all_unknown = production_scope_result(b_all.0, b_all.1);
    let all_admission = production_query_core::coverage_admission(all_unknown);
    assert(!all_unknown);
    assert(all_admission matches Err(
        production_query_core::CoverageAdmissionError::CoverageIncomplete,
    ));

    proof {
        assert(account_a[0] != account_b[0]);
        assert(east[3] != west[3]);
    }
    let a_for_b = production_scope_step_bytes(
        false, true, a, &kind, Some(&account_b), Some(&west), false,
    );
    let b_for_b = production_scope_step_bytes(
        a_for_b.0, a_for_b.1, b, &kind, Some(&account_b), Some(&west), true,
    );
    let account_b_eligible = production_scope_result(
        b_for_b.0, b_for_b.1,
    );
    let account_b_admission = production_query_core::coverage_admission(account_b_eligible);
    assert(account_b_eligible);
    assert(account_b_admission matches Ok(()));

    let a_for_a = production_scope_step_bytes(
        false, true, a, &kind, Some(&account_a), Some(&east), false,
    );
    let b_for_a = production_scope_step_bytes(
        a_for_a.0, a_for_a.1, b, &kind, Some(&account_a), Some(&east), true,
    );
    let account_a_unknown = production_scope_result(
        b_for_a.0, b_for_a.1,
    );
    let account_a_admission = production_query_core::coverage_admission(account_a_unknown);
    assert(!account_a_unknown);
    assert(account_a_admission matches Err(
        production_query_core::CoverageAdmissionError::CoverageIncomplete,
    ));

    let a_recovered = production_scope_step_bytes(
        false, true, a, &kind, Some(&account_a), Some(&east), true,
    );
    let b_recovered = production_scope_step_bytes(
        a_recovered.0, a_recovered.1, b, &kind, Some(&account_a), Some(&east), true,
    );
    let account_a_recovered = production_scope_result(
        b_recovered.0, b_recovered.1,
    );
    let account_a_recovered_admission =
        production_query_core::coverage_admission(account_a_recovered);
    assert(account_a_recovered);
    assert(account_a_recovered_admission matches Ok(()));
}

exec fn identity_repeat_and_projection_safety() {
    let duplicate = production_query_core::classify_identity_repeat(true, true);
    let conflict = production_query_core::classify_identity_repeat(true, false);
    let safe = production_query_core::projection_is_safe(true, true, true, true, true);
    let unknown_coverage = production_query_core::projection_is_safe(true, true, false, true, true);
    assert(duplicate == production_query_core::IdentityRepeat::Duplicate);
    assert(conflict == production_query_core::IdentityRepeat::Conflict);
    assert(safe);
    assert(!unknown_coverage);
}

fn main() {
}

} // verus!
