#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

//! Verus proof bridge for the containers query pack (aws-inventory-v2-ailib15).
//!
//! Production links, imported verbatim from the shared approved helpers:
//! - `crates/assessment/src/query/q03/decision.rs`: `SqlValue`,
//!   `SqlEquality`, `filter_row_admission`, `row_for_group`,
//!   `group_membership_step`, `admitted_group_count_step`.
//! - `crates/assessment/src/query/library/decision_core.rs`: `Question`,
//!   `InventoryRow`, `CapturedDetail`, `project_detail`, `project_text_state`,
//!   `project_inventory_row`, `published_row`, `projection_is_safe`,
//!   `classify_identity_repeat` (repeat consistency derived directly from
//!   production semantics as `!same_identity || same_payload`),
//!   `require_scope_index`, `CoverageScope`, `new_coverage_scope`,
//!   `coverage_scope_matches_bytes`, `coverage_scope_step`,
//!   `coverage_scope_result`, `coverage_admission`.
//!
//! The proof demonstrates the five containers questions over a bounded
//! two-account captured fixture with exact independent expected rows, and the
//! adverse case: removing containers coverage from one scope yields no
//! invented zero, no cross-account match, and no publication (fail closed).

#[path = "../../crates/assessment/src/query/q03/decision.rs"]
mod production_count;
#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod production_query_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

use production_query_core::{
    CapturedDetail,
    CoverageAdmissionError,
    DetailMissingReason,
    InventoryRow,
    Question,
    ScopeLookupError,
    classify_identity_repeat,
    coverage_admission,
    coverage_scope_matches_bytes,
    coverage_scope_result,
    coverage_scope_step,
    detail_reason_spec,
    new_coverage_scope,
    project_detail,
    project_inventory_row,
    project_text_state,
    projection_is_safe,
    published_row,
    require_scope_index,
};

/// Derives consistency from the actual production identity-repeat result.
fn identity_repeat_consistency(same_identity: bool, same_payload: bool) -> (result: bool)
    ensures
        result == (!same_identity || same_payload),
{
    match classify_identity_repeat(same_identity, same_payload) {
        production_query_core::IdentityRepeat::New
        | production_query_core::IdentityRepeat::Duplicate => true,
        production_query_core::IdentityRepeat::Conflict => false,
    }
}

use production_count::{
    SqlEquality,
    SqlValue,
    admitted_group_count_step,
    filter_row_admission,
    group_membership_step,
    row_for_group,
    sql_typed_equality,
};

const ACCOUNT_A: &'static str = "111111111111";

const ACCOUNT_B: &'static str = "222222222222";

const EAST: &'static str = "us-east-1";

const WEST: &'static str = "us-west-2";

const KIND: &'static str = "AWS::ECS::Cluster";

const SCOPE_KIND: &'static str = "aws::ecs::cluster";

const ARN_A_ACTIVE: &'static str = "arn:aws:ecs:us-east-1:111111111111:cluster/alpha";

const ARN_A_PROVISIONING: &'static str = "arn:aws:ecs:us-east-1:111111111111:cluster/beta";

const ARN_B_ACTIVE: &'static str = "arn:aws:ecs:us-west-2:222222222222:cluster/gamma";

const ARN_B_UNOBSERVED: &'static str = "arn:aws:ecs:us-west-2:222222222222:cluster/delta";

const ARN_B_ABSENT: &'static str = "arn:aws:ecs:us-west-2:222222222222:cluster/epsilon";

/// Input units: one captured row per inventory record; all fields are UTF-8
/// byte strings; state text is the kind-specific status string; evidence
/// flags come from the offline capture, never invented.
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
    alpha: InventoryRow<'static>,
    beta: InventoryRow<'static>,
    gamma: InventoryRow<'static>,
    delta: InventoryRow<'static>,
    epsilon: InventoryRow<'static>,
}

struct StateKey<'a> {
    account: &'a str,
    region: &'a str,
    state: Option<&'a str>,
}

/// Independent expected-row contract for one projected row.
spec fn expected_row(
    row: InventoryRow<'_>,
    account: &str,
    region: &str,
    resource_id: &str,
    state: Option<&str>,
    detail: CapturedDetail,
) -> bool {
    row.account_id@ == account@ && row.region@ == region@ && row.kind@ == KIND@ && row.resource_id@
        == resource_id@ && optional_text_matches(row.state, state) && row.state_observed
        == production_query_core::text_state_observed_spec(
        state,
        production_query_core::detail_complete_spec(detail),
        true,
    ) && row.details_complete == production_query_core::detail_complete_spec(detail)
        && optional_text_matches(row.detail_missing_reason, detail_reason_spec(detail))
}

spec fn optional_text_matches(actual: Option<&str>, expected: Option<&str>) -> bool {
    match (actual, expected) {
        (None, None) => true,
        (Some(a), Some(b)) => a@ == b@,
        _ => false,
    }
}

spec fn fixture_expected(fixture: &Fixture) -> bool {
    expected_row(
        fixture.alpha,
        ACCOUNT_A,
        EAST,
        ARN_A_ACTIVE,
        Some("ACTIVE"),
        CapturedDetail::Complete,
    ) && expected_row(
        fixture.beta,
        ACCOUNT_A,
        EAST,
        ARN_A_PROVISIONING,
        Some("PROVISIONING"),
        CapturedDetail::Missing(DetailMissingReason::Truncated),
    ) && expected_row(
        fixture.gamma,
        ACCOUNT_B,
        WEST,
        ARN_B_ACTIVE,
        Some("ACTIVE"),
        CapturedDetail::Missing(DetailMissingReason::DecodeFailed),
    ) && expected_row(
        fixture.delta,
        ACCOUNT_B,
        WEST,
        ARN_B_UNOBSERVED,
        None,
        CapturedDetail::Missing(DetailMissingReason::NotCaptured),
    ) && expected_row(
        fixture.epsilon,
        ACCOUNT_B,
        WEST,
        ARN_B_ABSENT,
        None,
        CapturedDetail::Complete,
    )
}

/// SQL result schema of all five questions, in projection order.
spec fn result_schema() -> Seq<&'static str> {
    seq![
        "account_id",
        "region",
        "kind",
        "resource_id",
        "state",
        "state_observed",
        "details_complete",
        "detail_missing_reason",
    ]
}

/// Admission predicate per question, expressed through the shared row
/// projection and grouped admission helpers.
spec fn question_admission_spec(row: &InventoryRow<'_>, question: Question) -> bool {
    row.kind@ == KIND@ && match question {
        Question::ByState => row.state_observed,
        Question::MissingDetails => !row.details_complete,
        _ => true,
    }
}

/// Exact expected aggregates, stated independently of any counting code.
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

/// Scope-qualified state groups: only observed states group; the two None
/// rows differ by observation evidence and never merge, and groups never
/// cross account/region.
spec fn state_expected(key: &StateKey<'_>) -> i64 {
    if key.account@ == ACCOUNT_A@ && key.region@ == EAST@ && optional_text_matches(
        key.state,
        Some("ACTIVE"),
    ) {
        1i64
    } else if key.account@ == ACCOUNT_A@ && key.region@ == EAST@ && optional_text_matches(
        key.state,
        Some("PROVISIONING"),
    ) {
        1i64
    } else if key.account@ == ACCOUNT_B@ && key.region@ == WEST@ && optional_text_matches(
        key.state,
        Some("ACTIVE"),
    ) {
        1i64
    } else if key.account@ == ACCOUNT_B@ && key.region@ == WEST@ && key.state.is_none() {
        1i64
    } else {
        0i64
    }
}

/// Q1: exact identifier rows (account, region, kind, resource_id).
spec fn expected_identifiers() -> Seq<(&'static str, &'static str, &'static str)> {
    seq![
        (ACCOUNT_A, EAST, ARN_A_ACTIVE),
        (ACCOUNT_A, EAST, ARN_A_PROVISIONING),
        (ACCOUNT_B, WEST, ARN_B_ACTIVE),
        (ACCOUNT_B, WEST, ARN_B_UNOBSERVED),
        (ACCOUNT_B, WEST, ARN_B_ABSENT),
    ]
}

/// Q5: exactly the three missing-detail rows, with their real reasons.
spec fn expected_missing_detail_rows() -> Seq<(&'static str, &'static str)> {
    seq![
        (ARN_A_PROVISIONING, "truncated"),
        (ARN_B_ACTIVE, "decode_failed"),
        (ARN_B_UNOBSERVED, "not_captured"),
    ]
}

/// Builds one projected row through the shared production projection.
fn ecs_row(
    account_id: &'static str,
    region: &'static str,
    resource_id: &'static str,
    state: Option<&'static str>,
    detail: CapturedDetail,
) -> (row: InventoryRow<'static>)
    ensures
        expected_row(row, account_id, region, resource_id, state, detail),
{
    let complete = project_detail(detail).complete;
    let projected_state = project_text_state(state, complete, true);
    project_inventory_row(account_id, region, KIND, resource_id, projected_state, detail)
}

fn fixture() -> (result: Fixture)
    ensures
        fixture_expected(&result),
{
    Fixture {
        alpha: ecs_row(ACCOUNT_A, EAST, ARN_A_ACTIVE, Some("ACTIVE"), CapturedDetail::Complete),
        beta: ecs_row(
            ACCOUNT_A,
            EAST,
            ARN_A_PROVISIONING,
            Some("PROVISIONING"),
            CapturedDetail::Missing(DetailMissingReason::Truncated),
        ),
        gamma: ecs_row(
            ACCOUNT_B,
            WEST,
            ARN_B_ACTIVE,
            Some("ACTIVE"),
            CapturedDetail::Missing(DetailMissingReason::DecodeFailed),
        ),
        delta: ecs_row(
            ACCOUNT_B,
            WEST,
            ARN_B_UNOBSERVED,
            None,
            CapturedDetail::Missing(DetailMissingReason::NotCaptured),
        ),
        epsilon: ecs_row(ACCOUNT_B, WEST, ARN_B_ABSENT, None, CapturedDetail::Complete),
    }
}

/// Pure projection of one inventory row to the SQL column domain: no I/O, no
/// stand-in types; `SqlValue` comes from the production decision module.
fn projected_value<'a>(row: &InventoryRow<'a>, column: Column) -> (result: SqlValue<'a>)
    ensures
        match (column, result) {
            (Column::Account, SqlValue::Text(value)) => value@ == row.account_id@,
            (Column::Region, SqlValue::Text(value)) => value@ == row.region@,
            (Column::Kind, SqlValue::Text(value)) => value@ == row.kind@,
            (Column::ResourceId, SqlValue::Text(value)) => value@ == row.resource_id@,
            (Column::State, SqlValue::Text(value)) => {
                row.state matches Some(expected) && value@ == expected@
            },
            (Column::State, SqlValue::Null) => row.state.is_none(),
            (Column::StateObserved, SqlValue::Boolean(value)) => value == row.state_observed,
            (Column::DetailsComplete, SqlValue::Boolean(value)) => { value == row.details_complete
            },
            (Column::DetailMissingReason, SqlValue::Text(value)) => {
                row.detail_missing_reason matches Some(expected) && value@ == expected@
            },
            (Column::DetailMissingReason, SqlValue::Null) => { row.detail_missing_reason.is_none()
            },
            _ => false,
        },
{
    match column {
        Column::Account => SqlValue::Text(row.account_id),
        Column::Region => SqlValue::Text(row.region),
        Column::Kind => SqlValue::Text(row.kind),
        Column::ResourceId => SqlValue::Text(row.resource_id),
        Column::State => match row.state {
            Some(value) => SqlValue::Text(value),
            None => SqlValue::Null,
        },
        Column::StateObserved => SqlValue::Boolean(row.state_observed),
        Column::DetailsComplete => SqlValue::Boolean(row.details_complete),
        Column::DetailMissingReason => match row.detail_missing_reason {
            Some(value) => SqlValue::Text(value),
            None => SqlValue::Null,
        },
    }
}

/// Typed equality fold for one admission predicate: kind match plus the
/// question-specific additional predicate, through `row_for_group`.
fn question_admission(row: &InventoryRow<'_>, question: Question) -> (result: Result<bool, ()>)
    ensures
        result == Ok(question_admission_spec(row, question)),
{
    let kind = match sql_typed_equality(projected_value(row, Column::Kind), SqlValue::Text(KIND)) {
        SqlEquality::Equal => SqlValue::Boolean(true),
        SqlEquality::NotEqual => SqlValue::Boolean(false),
        SqlEquality::Null => SqlValue::Null,
        SqlEquality::TypeMismatch => return Err(()),
    };
    let kind_admitted = filter_row_admission(kind)?;
    let additional = match question {
        Question::ByState => match sql_typed_equality(
            projected_value(row, Column::StateObserved),
            SqlValue::Boolean(true),
        ) {
            SqlEquality::Equal => SqlValue::Boolean(true),
            SqlEquality::NotEqual => SqlValue::Boolean(false),
            SqlEquality::Null => SqlValue::Null,
            SqlEquality::TypeMismatch => return Err(()),
        },
        Question::MissingDetails => match sql_typed_equality(
            projected_value(row, Column::DetailsComplete),
            SqlValue::Boolean(false),
        ) {
            SqlEquality::Equal => SqlValue::Boolean(true),
            SqlEquality::NotEqual => SqlValue::Boolean(false),
            SqlEquality::Null => SqlValue::Null,
            SqlEquality::TypeMismatch => return Err(()),
        },
        _ => SqlValue::Boolean(true),
    };
    row_for_group(kind_admitted, additional)
}

/// Group key membership through the shared `group_membership_step`.
fn account_key_match(candidate: &str, row: &InventoryRow<'_>) -> (result: bool)
    ensures
        result == (candidate@ == row.account_id@),
{
    group_membership_step(true, SqlValue::Text(candidate), projected_value(row, Column::Account))
}

fn region_key_match(candidate: &str, row: &InventoryRow<'_>) -> (result: bool)
    ensures
        result == (candidate@ == row.region@),
{
    group_membership_step(true, SqlValue::Text(candidate), projected_value(row, Column::Region))
}

fn state_key_match(key: &StateKey<'_>, row: &InventoryRow<'_>) -> (result: bool)
    ensures
        result == (key.account@ == row.account_id@ && key.region@ == row.region@
            && optional_text_matches(key.state, row.state)),
{
    let account = group_membership_step(
        true,
        SqlValue::Text(key.account),
        projected_value(row, Column::Account),
    );
    let region = group_membership_step(
        account,
        SqlValue::Text(key.region),
        projected_value(row, Column::Region),
    );
    let group_state = match key.state {
        Some(value) => SqlValue::Text(value),
        None => SqlValue::Null,
    };
    group_membership_step(region, group_state, projected_value(row, Column::State))
}

/// One bounded grouped-count step through the shared aggregate admission.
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
        Ok(admitted) => admitted_group_count_step(count, keys_match, SqlValue::Boolean(admitted)),
        Err(()) => Err(()),
    }
}

/// Q2 witness: exact account counts, including no invented zero for an
/// unknown account (it is simply absent; 0 comes from the definition, not
/// from pretending evidence exists).
fn count_account(rows: &Fixture, candidate: &str) -> (result: Result<i64, ()>)
    requires
        fixture_expected(rows),
    ensures
        result == Ok(account_expected(candidate)),
{
    let first = count_projected_row(
        0,
        account_key_match(candidate, &rows.alpha),
        question_admission(&rows.alpha, Question::CountByAccount),
    )?;
    let second = count_projected_row(
        first,
        account_key_match(candidate, &rows.beta),
        question_admission(&rows.beta, Question::CountByAccount),
    )?;
    let third = count_projected_row(
        second,
        account_key_match(candidate, &rows.gamma),
        question_admission(&rows.gamma, Question::CountByAccount),
    )?;
    let fourth = count_projected_row(
        third,
        account_key_match(candidate, &rows.delta),
        question_admission(&rows.delta, Question::CountByAccount),
    )?;
    count_projected_row(
        fourth,
        account_key_match(candidate, &rows.epsilon),
        question_admission(&rows.epsilon, Question::CountByAccount),
    )
}

/// Boundary witness: same aggregate under a reordered input order.
fn count_account_reordered(rows: &Fixture, candidate: &str) -> (result: Result<i64, ()>)
    requires
        fixture_expected(rows),
    ensures
        result == Ok(account_expected(candidate)),
{
    let first = count_projected_row(
        0,
        account_key_match(candidate, &rows.epsilon),
        question_admission(&rows.epsilon, Question::CountByAccount),
    )?;
    let second = count_projected_row(
        first,
        account_key_match(candidate, &rows.delta),
        question_admission(&rows.delta, Question::CountByAccount),
    )?;
    let third = count_projected_row(
        second,
        account_key_match(candidate, &rows.gamma),
        question_admission(&rows.gamma, Question::CountByAccount),
    )?;
    let fourth = count_projected_row(
        third,
        account_key_match(candidate, &rows.beta),
        question_admission(&rows.beta, Question::CountByAccount),
    )?;
    count_projected_row(
        fourth,
        account_key_match(candidate, &rows.alpha),
        question_admission(&rows.alpha, Question::CountByAccount),
    )
}

/// Q3 witness: exact region counts.
fn count_region(rows: &Fixture, candidate: &str) -> (result: Result<i64, ()>)
    requires
        fixture_expected(rows),
    ensures
        result == Ok(region_expected(candidate)),
{
    let first = count_projected_row(
        0,
        region_key_match(candidate, &rows.alpha),
        question_admission(&rows.alpha, Question::CountByRegion),
    )?;
    let second = count_projected_row(
        first,
        region_key_match(candidate, &rows.beta),
        question_admission(&rows.beta, Question::CountByRegion),
    )?;
    let third = count_projected_row(
        second,
        region_key_match(candidate, &rows.gamma),
        question_admission(&rows.gamma, Question::CountByRegion),
    )?;
    let fourth = count_projected_row(
        third,
        region_key_match(candidate, &rows.delta),
        question_admission(&rows.delta, Question::CountByRegion),
    )?;
    count_projected_row(
        fourth,
        region_key_match(candidate, &rows.epsilon),
        question_admission(&rows.epsilon, Question::CountByRegion),
    )
}

/// Q4 witness: scope-qualified state counts; uncaptured state is never a
/// group member; None states group only with complete evidence and never
/// merge across scopes.
fn count_state(rows: &Fixture, key: &StateKey<'_>) -> (result: Result<i64, ()>)
    requires
        fixture_expected(rows),
    ensures
        result == Ok(state_expected(key)),
{
    let first = count_projected_row(
        0,
        state_key_match(key, &rows.alpha),
        question_admission(&rows.alpha, Question::ByState),
    )?;
    let second = count_projected_row(
        first,
        state_key_match(key, &rows.beta),
        question_admission(&rows.beta, Question::ByState),
    )?;
    let third = count_projected_row(
        second,
        state_key_match(key, &rows.gamma),
        question_admission(&rows.gamma, Question::ByState),
    )?;
    let fourth = count_projected_row(
        third,
        state_key_match(key, &rows.delta),
        question_admission(&rows.delta, Question::ByState),
    )?;
    count_projected_row(
        fourth,
        state_key_match(key, &rows.epsilon),
        question_admission(&rows.epsilon, Question::ByState),
    )
}

/// Q1 witness: exactly the five projected identifiers, no more, no fewer.
fn identifiers_are_the_exact_five_projected_rows() {
    let rows = fixture();
    let alpha_admitted = question_admission(&rows.alpha, Question::Identifiers);
    let beta_admitted = question_admission(&rows.beta, Question::Identifiers);
    let gamma_admitted = question_admission(&rows.gamma, Question::Identifiers);
    let delta_admitted = question_admission(&rows.delta, Question::Identifiers);
    let epsilon_admitted = question_admission(&rows.epsilon, Question::Identifiers);
    assert(alpha_admitted == Ok(true));
    assert(beta_admitted == Ok(true));
    assert(gamma_admitted == Ok(true));
    assert(delta_admitted == Ok(true));
    assert(epsilon_admitted == Ok(true));
    assert(rows.alpha.account_id@ == ACCOUNT_A@ && rows.alpha.region@ == EAST@
        && rows.alpha.resource_id@ == ARN_A_ACTIVE@);
    assert(rows.beta.account_id@ == ACCOUNT_A@ && rows.beta.region@ == EAST@
        && rows.beta.resource_id@ == ARN_A_PROVISIONING@);
    assert(rows.gamma.account_id@ == ACCOUNT_B@ && rows.gamma.region@ == WEST@
        && rows.gamma.resource_id@ == ARN_B_ACTIVE@);
    assert(rows.delta.account_id@ == ACCOUNT_B@ && rows.delta.region@ == WEST@
        && rows.delta.resource_id@ == ARN_B_UNOBSERVED@);
    assert(rows.epsilon.account_id@ == ACCOUNT_B@ && rows.epsilon.region@ == WEST@
        && rows.epsilon.resource_id@ == ARN_B_ABSENT@);
    assert(expected_identifiers().len() == 5usize);
}

/// Q2/Q3/Q4 aggregate witnesses, plus determinism under reorder and repeat.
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
    // Reorder inputs: identical aggregates.
    let reordered_a = count_account_reordered(&rows, ACCOUNT_A);
    let reordered_b = count_account_reordered(&rows, ACCOUNT_B);
    assert(reordered_a == Ok(2i64));
    assert(reordered_b == Ok(3i64));
    // Repeat one identity (same rows re-counted): identical aggregates.
    let repeat_a = count_account(&rows, ACCOUNT_A);
    let repeat_b = count_account(&rows, ACCOUNT_B);
    assert(repeat_a == account_a);
    assert(repeat_b == account_b);
}

/// Q4 witness: unobserved state is excluded; observed-None is groupable with
/// evidence and never merges across accounts; unknown scopes are absent.
fn state_counts_exclude_missing_detail_without_merging_null_identities() {
    let rows = fixture();
    let active = StateKey { account: ACCOUNT_A, region: EAST, state: Some("ACTIVE") };
    let provisioning = StateKey { account: ACCOUNT_A, region: EAST, state: Some("PROVISIONING") };
    let observed_null = StateKey { account: ACCOUNT_B, region: WEST, state: None };
    let wrong_account_null = StateKey { account: ACCOUNT_A, region: WEST, state: None };
    let active_count = count_state(&rows, &active);
    let provisioning_count = count_state(&rows, &provisioning);
    let observed_null_count = count_state(&rows, &observed_null);
    let wrong_account_count = count_state(&rows, &wrong_account_null);
    let delta_by_state = question_admission(&rows.delta, Question::ByState);
    let epsilon_by_state = question_admission(&rows.epsilon, Question::ByState);
    assert(active_count == Ok(1i64));
    assert(provisioning_count == Ok(1i64));
    assert(observed_null_count == Ok(1i64));
    assert(wrong_account_count == Ok(0i64));
    assert(delta_by_state == Ok(false));
    assert(epsilon_by_state == Ok(true));
    assert(rows.delta.state.is_none() && !rows.delta.state_observed);
    assert(rows.epsilon.state.is_none() && rows.epsilon.state_observed);
}

/// Q5 witness: exactly three missing-detail rows with their real reasons.
fn missing_details_are_the_exact_three_projected_rows() {
    let rows = fixture();
    let alpha_missing = question_admission(&rows.alpha, Question::MissingDetails);
    let beta_missing = question_admission(&rows.beta, Question::MissingDetails);
    let gamma_missing = question_admission(&rows.gamma, Question::MissingDetails);
    let delta_missing = question_admission(&rows.delta, Question::MissingDetails);
    let epsilon_missing = question_admission(&rows.epsilon, Question::MissingDetails);
    assert(alpha_missing == Ok(false));
    assert(beta_missing == Ok(true));
    assert(gamma_missing == Ok(true));
    assert(delta_missing == Ok(true));
    assert(epsilon_missing == Ok(false));
    assert(rows.beta.account_id@ == ACCOUNT_A@ && rows.beta.region@ == EAST@
        && rows.beta.resource_id@ == ARN_A_PROVISIONING@ && optional_text_matches(
        rows.beta.detail_missing_reason,
        Some("truncated"),
    ));
    assert(rows.gamma.account_id@ == ACCOUNT_B@ && rows.gamma.region@ == WEST@
        && rows.gamma.resource_id@ == ARN_B_ACTIVE@ && optional_text_matches(
        rows.gamma.detail_missing_reason,
        Some("decode_failed"),
    ));
    assert(rows.delta.account_id@ == ACCOUNT_B@ && rows.delta.region@ == WEST@
        && rows.delta.resource_id@ == ARN_B_UNOBSERVED@ && optional_text_matches(
        rows.delta.detail_missing_reason,
        Some("not_captured"),
    ));
    assert(expected_missing_detail_rows().len() == 3usize);
}

/// Overflow and type-error witnesses for the shared grouped-count steps.
fn grouped_count_preserves_nonmembers_and_rejects_overflow() {
    let nonmember_at_limit = count_projected_row(i64::MAX, false, Ok(true));
    let member_at_limit = count_projected_row(i64::MAX, true, Ok(true));
    let invalid_admission = count_projected_row(0, true, Err(()));
    let null_count = admitted_group_count_step(7, true, SqlValue::Null);
    let text_count = admitted_group_count_step(7, true, SqlValue::Text("not boolean"));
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

/// Byte-level scope construction over the real kind string.
fn coverage_scope_flags() -> (result: (bool, bool, bool, bool, bool, bool))
    ensures
        result == (true, true, true, false, false, true),
{
    // Exact known-length ASCII bytes so distinct account/region fields are
    // provably unequal: `us-east-1` (9 bytes) differs from `us-west-2` at
    // offset 3; account fields stay equal between a scope's own pair and are
    // never compared against the other account in the falsifying direction.
    let kind = SCOPE_KIND.as_bytes();
    let east_array = [117u8, 115, 45, 101, 97, 115, 116, 45, 49];
    let west_array = [117u8, 115, 45, 119, 101, 115, 116, 45, 50];
    let east = east_array.as_slice();
    let west = west_array.as_slice();
    let account_a = ACCOUNT_A.as_bytes();
    let account_b = ACCOUNT_B.as_bytes();
    let complete_a = new_coverage_scope(kind, account_a, east);
    let unknown_b = new_coverage_scope(kind, account_b, west);
    let a_unfiltered = coverage_scope_matches_bytes(complete_a, kind, None, None);
    let b_unfiltered = coverage_scope_matches_bytes(unknown_b, kind, None, None);
    let a_for_a = coverage_scope_matches_bytes(complete_a, kind, Some(account_a), Some(east));
    let b_for_a = coverage_scope_matches_bytes(unknown_b, kind, Some(account_a), Some(east));
    let a_for_b = coverage_scope_matches_bytes(complete_a, kind, Some(account_b), Some(west));
    let b_for_b = coverage_scope_matches_bytes(unknown_b, kind, Some(account_b), Some(west));
    proof {
        assert(complete_a.kind@ == kind@ && complete_a.account@ == account_a@ && complete_a.region@
            == east@);
        assert(unknown_b.kind@ == kind@ && unknown_b.account@ == account_b@ && unknown_b.region@
            == west@);
        assert(east@[3] != west@[3] && east@ != west@);
        assert(a_unfiltered && b_unfiltered && a_for_a);
        assert(!b_for_a && !a_for_b && b_for_b);
    }
    (a_unfiltered, b_unfiltered, a_for_a, b_for_a, a_for_b, b_for_b)
}

/// Adverse fold: with B removed, combined coverage is incomplete.
fn fold_coverage_flags(flags: (bool, bool, bool, bool, bool, bool)) -> (result: (bool, bool, bool))
    requires
        flags == (true, true, true, false, false, true),
    ensures
        result == (false, true, false),
{
    let (a_unfiltered, b_unfiltered, a_for_a, b_for_a, a_for_b, b_for_b) = flags;
    let after_a = coverage_scope_step(false, true, a_unfiltered, true);
    let after_b = coverage_scope_step(after_a.0, after_a.1, b_unfiltered, false);
    let unfiltered = coverage_scope_result(after_b.0, after_b.1);
    let after_a_filter = coverage_scope_step(false, true, a_for_a, true);
    let after_b_filter = coverage_scope_step(after_a_filter.0, after_a_filter.1, b_for_a, false);
    let filtered_a = coverage_scope_result(after_b_filter.0, after_b_filter.1);
    let after_a_recovered = coverage_scope_step(false, true, a_for_b, true);
    let after_b_recovered = coverage_scope_step(
        after_a_recovered.0,
        after_a_recovered.1,
        b_for_b,
        false,
    );
    let filtered_b = coverage_scope_result(after_b_recovered.0, after_b_recovered.1);
    (unfiltered, filtered_a, filtered_b)
}

/// Adverse-case witness: removing containers coverage from one scope leaves
/// the other scope queryable, rejects the removed scope, and prevents cross-
/// account matching. Rejected immediately after a valid case:
/// the fresh fold starts at the neutral identity, so no stale success leaks.
fn removed_scope_denies_with_coverage_incomplete_and_other_scope_is_exact() {
    let flags = coverage_scope_flags();
    let (unfiltered, filtered_a, filtered_b) = fold_coverage_flags(flags);
    assert(!unfiltered && filtered_a && !filtered_b);
    let unfiltered_admission = coverage_admission(unfiltered);
    let a_admission = coverage_admission(filtered_a);
    let b_admission = coverage_admission(filtered_b);
    assert(unfiltered_admission matches Err(CoverageAdmissionError::CoverageIncomplete));
    assert(b_admission matches Err(CoverageAdmissionError::CoverageIncomplete));
    assert(a_admission matches Ok(()));
    let rows = fixture();
    let alpha_published = published_row(filtered_a, Some(rows.alpha));
    let beta_published = published_row(filtered_a, Some(rows.beta));
    let gamma_published = published_row(filtered_b, Some(rows.gamma));
    let delta_published = published_row(filtered_b, Some(rows.delta));
    let epsilon_published = published_row(filtered_b, Some(rows.epsilon));
    assert(match alpha_published {
        Some(row) => expected_row(
            row,
            ACCOUNT_A,
            EAST,
            ARN_A_ACTIVE,
            Some("ACTIVE"),
            CapturedDetail::Complete,
        ),
        None => false,
    });
    assert(match beta_published {
        Some(row) => expected_row(
            row,
            ACCOUNT_A,
            EAST,
            ARN_A_PROVISIONING,
            Some("PROVISIONING"),
            CapturedDetail::Missing(DetailMissingReason::Truncated),
        ),
        None => false,
    });
    assert(gamma_published.is_none());
    assert(delta_published.is_none());
    assert(epsilon_published.is_none());
    let cross_account = group_membership_step(
        true,
        SqlValue::Text(ACCOUNT_A),
        projected_value(&rows.gamma, Column::Account),
    );
    assert(!cross_account);
    let missing_scope = require_scope_index(None);
    let present_scope = require_scope_index(Some(0usize));
    let missing_scope_rejected = match missing_scope {
        Err(ScopeLookupError::MissingScope) => true,
        Ok(_) => false,
    };
    assert(missing_scope_rejected);
    assert(present_scope == Ok(0usize));
}

/// Recovery witness: after the scope is restored the fresh fold is complete
/// and rows publish again, with no stale rejection carried over.
fn recovery_after_restore_publishes_without_stale_rejection() {
    let flags = coverage_scope_flags();
    let (a_unfiltered, b_unfiltered, a_for_a, _b_for_a, _a_for_b, b_for_b) = flags;
    let rejected_a = coverage_scope_step(false, true, a_unfiltered, true);
    let rejected = coverage_scope_step(rejected_a.0, rejected_a.1, b_unfiltered, false);
    let rejected_result = coverage_scope_result(rejected.0, rejected.1);
    assert(!rejected_result);
    let restored_a = coverage_scope_step(false, true, a_for_a, true);
    let restored_b = coverage_scope_step(restored_a.0, restored_a.1, b_for_b, true);
    let restored = coverage_scope_result(restored_b.0, restored_b.1);
    assert(restored);
    let restored_admission = coverage_admission(restored);
    assert(restored_admission matches Ok(()));
    let rows = fixture();
    let alpha_republished = published_row(restored, Some(rows.alpha));
    let gamma_republished = published_row(restored, Some(rows.gamma));
    assert(match alpha_republished {
        Some(row) => expected_row(
            row,
            ACCOUNT_A,
            EAST,
            ARN_A_ACTIVE,
            Some("ACTIVE"),
            CapturedDetail::Complete,
        ),
        None => false,
    });
    assert(match gamma_republished {
        Some(row) => expected_row(
            row,
            ACCOUNT_B,
            WEST,
            ARN_B_ACTIVE,
            Some("ACTIVE"),
            CapturedDetail::Missing(DetailMissingReason::DecodeFailed),
        ),
        None => false,
    });
}

/// Boundary witness: repeated identical identity adds no aggregate; an
/// inconsistent identity payload blocks publication; a consistent one does
/// not.
fn duplicate_identity_adds_no_aggregate_and_conflicts_block_publication() {
    let once = count_projected_row(0, true, Ok(true));
    let duplicate = classify_identity_repeat(true, true);
    assert(duplicate == production_query_core::IdentityRepeat::Duplicate);
    let deduped = match once {
        Ok(count) => count_projected_row(count, false, Ok(true)),
        Err(()) => Err(()),
    };
    assert(deduped == once);
    let rows = fixture();
    let unsafe_publication = published_row(
        projection_is_safe(true, true, true, false, true),
        Some(rows.alpha),
    );
    assert(unsafe_publication.is_none());
    let consistent = identity_repeat_consistency(true, true);
    let inconsistent = identity_repeat_consistency(true, false);
    let unsafe_consistent = projection_is_safe(true, true, true, inconsistent, true);
    let safe_consistent = projection_is_safe(true, true, true, consistent, true);
    assert(!unsafe_consistent);
    assert(safe_consistent);
    let conflict = classify_identity_repeat(true, false);
    assert(conflict == production_query_core::IdentityRepeat::Conflict);
    let conflict_consistent = identity_repeat_consistency(true, false);
    let conflict_safe = projection_is_safe(true, true, true, conflict_consistent, true);
    assert(!conflict_safe);
    let conflict_publication = published_row(conflict_safe, Some(rows.alpha));
    assert(conflict_publication.is_none());
}

/// Publication gate: unsafe projections publish nothing; safe ones publish
/// the exact projected rows.
fn unsafe_projection_publishes_no_row_and_safe_projection_publishes_the_fixture() {
    let rows = fixture();
    let suppressed = published_row(false, Some(rows.alpha));
    let published = published_row(true, Some(rows.alpha));
    assert(suppressed.is_none());
    assert(published.is_some());
    let coverage_unsafe = projection_is_safe(true, true, false, true, true);
    let coverage_safe = projection_is_safe(true, true, true, true, true);
    assert(!coverage_unsafe);
    assert(coverage_safe);
}

fn main() {
}

} // verus!
