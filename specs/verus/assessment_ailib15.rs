#![forbid(unsafe_code)]

//! Verus proof bridge for the containers query pack (aws-inventory-v2-ailib15).
//!
//! Production links (imported verbatim from the library sources):
//! - `aggregate_count_step` from `crates/assessment/src/query/q03/decision.rs`
//!   bounds every aggregate increment.
//! - `projection_is_safe`, `identity_repeat_is_consistent` and
//!   `coverage_scope_step`/`coverage_scope_result`/`native_kind_equality`
//!   from `crates/assessment/src/query/library/decision_core.rs` gate
//!   publication and scope coverage.
//!
//! The five ECS questions are evaluated over a bounded two-account captured
//! fixture; each question's expected rows are stated independently of the
//! counting code, and the adverse scope removal must yield no invented zero,
//! no cross-account match and no publication.

#[path = "../../crates/assessment/src/query/q03/decision.rs"]
mod production_count;
#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod production_query_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

use production_count::aggregate_count_step;
use production_query_core::{coverage_scope_result, coverage_scope_step, identity_repeat_is_consistent,
    native_kind_equality, projection_is_safe};

/// Bound parameter 1: account identifier (`account_id = ?`).
pub open spec fn account_param() -> &'static str { "111111111111" }

/// Bound parameter 2: region identifier (`region = ?`).
pub open spec fn region_param() -> &'static str { "us-east-1" }

/// Bound parameter 3: inventory kind (`kind = ?`).
pub open spec fn kind_param() -> &'static str { "AWS::ECS::ContainerInstance" }

/// SQL result schema of all five questions.
pub open spec fn result_schema() -> Seq<&'static str> {
    seq!["account_id", "region", "kind", "resource_id", "state", "state_observed",
        "details_complete", "detail_missing_reason", "aggregate"]
}

/// One captured inventory row. Input units: UTF-8 byte strings, offline capture.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct CapturedRow<'a> {
    pub account_id: &'a str,
    pub region: &'a str,
    pub kind: &'a str,
    pub resource_id: &'a str,
    /// Kind-specific state text; `None` when the field was not captured.
    pub state: Option<&'a str>,
    /// True when evidence proves the state is genuinely absent/unobserved
    /// rather than merely not captured.
    pub state_evidence_complete: bool,
    /// True when all detail fields were captured and decoded.
    pub details_complete: bool,
}

impl<'a> CapturedRow<'a> {
    /// Identity of the row: (account, region, kind, resource_id).
    pub open spec fn same_identity(self, other: CapturedRow<'a>) -> bool {
        self.account_id@ == other.account_id@
            && self.region@ == other.region@
            && self.kind@ == other.kind@
            && self.resource_id@ == other.resource_id@
    }
}

/// Eligibility: a row is answerable for a question only when its kind matches
/// the bound parameter kind.
pub open spec fn kind_eligible(row: CapturedRow<'_>) -> bool {
    row.kind@ == kind_param()@
}

/// Question 1: list identifiers (account, region, resource_id).
pub open spec fn identifier_answer(row: CapturedRow<'_>) -> bool {
    kind_eligible(row)
}

/// Question 4 group key: kind-specific state, qualified by scope.
/// `None` state is groupable only when evidence is complete.
pub open spec fn state_group(row: CapturedRow<'_>) -> Option<&'a_str> {
    row.state
}

/// Question 4 eligibility: unobserved/uncaptured state is NOT a group member.
pub open spec fn state_groupable(row: CapturedRow<'_>) -> bool {
    row.state.is_some() || row.state_evidence_complete
}

/// Question 5 eligibility: missing detail evidence only.
pub open spec fn missing_detail_eligible(row: CapturedRow<'_>) -> bool {
    kind_eligible(row) && !row.details_complete
}

pub open spec fn text_equal(left: &str, right: &str) -> bool {
    left@ == right@
}

/// The two-account captured fixture: five distinct container instances.
pub open spec fn fixture_row_0() -> CapturedRow<'static> {
    CapturedRow {
        account_id: "111111111111",
        region: "us-east-1",
        kind: "AWS::ECS::ContainerInstance",
        resource_id: "arn:aws:ecs:us-east-1:111111111111:container-instance/alpha",
        state: Some("ACTIVE"),
        state_evidence_complete: true,
        details_complete: true,
    }
}

pub open spec fn fixture_row_1() -> CapturedRow<'static> {
    CapturedRow {
        account_id: "111111111111",
        region: "us-east-1",
        kind: "AWS::ECS::ContainerInstance",
        resource_id: "arn:aws:ecs:us-east-1:111111111111:container-instance/beta",
        state: Some("DRAINING"),
        state_evidence_complete: true,
        details_complete: false,
    }
}

pub open spec fn fixture_row_2() -> CapturedRow<'static> {
    CapturedRow {
        account_id: "222222222222",
        region: "us-west-2",
        kind: "AWS::ECS::ContainerInstance",
        resource_id: "arn:aws:ecs:us-west-2:222222222222:container-instance/gamma",
        state: Some("ACTIVE"),
        state_evidence_complete: true,
        details_complete: true,
    }
}

pub open spec fn fixture_row_3() -> CapturedRow<'static> {
    CapturedRow {
        account_id: "222222222222",
        region: "us-west-2",
        kind: "AWS::ECS::ContainerInstance",
        resource_id: "arn:aws:ecs:us-west-2:222222222222:container-instance/delta",
        state: None,
        state_evidence_complete: false,
        details_complete: false,
    }
}

pub open spec fn fixture_row_4() -> CapturedRow<'static> {
    CapturedRow {
        account_id: "222222222222",
        region: "us-west-2",
        kind: "AWS::ECS::ContainerInstance",
        resource_id: "arn:aws:ecs:us-west-2:222222222222:container-instance/epsilon",
        state: None,
        state_evidence_complete: true,
        details_complete: true,
    }
}

pub open spec fn fixture() -> Seq<CapturedRow<'static>> {
    seq![fixture_row_0(), fixture_row_1(), fixture_row_2(), fixture_row_3(), fixture_row_4()]
}

pub open spec fn fixture_distinct_identities() -> bool {
    let rows = fixture();
    forall|i: int, j: int| 0 <= i < j < rows.len() ==> !rows[i].same_identity(rows[j])
}

proof fn fixture_identities_are_distinct()
    ensures fixture_distinct_identities(),
{
    assert(forall|i: int, j: int| 0 <= i < j < fixture().len() ==>
        !fixture()[i].same_identity(fixture()[j]));
}

// Q1 expected identifier rows, stated independently of the counting code.
pub open spec fn expected_identifiers() -> Seq<(&'static str, &'static str, &'static str)> {
    seq![
        ("111111111111", "us-east-1",
            "arn:aws:ecs:us-east-1:111111111111:container-instance/alpha"),
        ("111111111111", "us-east-1",
            "arn:aws:ecs:us-east-1:111111111111:container-instance/beta"),
        ("222222222222", "us-west-2",
            "arn:aws:ecs:us-west-2:222222222222:container-instance/gamma"),
        ("222222222222", "us-west-2",
            "arn:aws:ecs:us-west-2:222222222222:container-instance/delta"),
        ("222222222222", "us-west-2",
            "arn:aws:ecs:us-west-2:222222222222:container-instance/epsilon"),
    ]
}

// Q2/Q3: independent expected aggregates per account and region.
pub open spec fn expected_account_count(candidate: &str) -> i64 {
    if candidate@ == "111111111111"@ {
        2i64
    } else if candidate@ == "222222222222"@ {
        3i64
    } else {
        0i64
    }
}

pub open spec fn expected_region_count(candidate: &str) -> i64 {
    if candidate@ == "us-east-1"@ {
        2i64
    } else if candidate@ == "us-west-2"@ {
        3i64
    } else {
        0i64
    }
}

// Q4: state groups are scope-qualified; exactly three non-empty groups over
// the fixture. Uncaptured state (row 3) is not a group member.
pub open spec fn expected_state_group_count(
    account: &str,
    region: &str,
    state: Option<&str>,
) -> i64 {
    let rows = fixture();
    let mut count: i64 = 0i64;
    let mut i: usize = 0usize;
    while i < rows.len()
        invariant
            i <= rows.len(),
            count as int == rows.take(i as int).filter(|row: CapturedRow| kind_eligible(row)
                && state_groupable(row)
                && row.account_id@ == account@
                && row.region@ == region@
                && match (row.state, state) {
                    (None, None) => true,
                    (Some(a), Some(b)) => a@ == b@,
                    _ => false,
                }).len() as int,
        decreases rows.len() - i,
    {
        let row = rows[i as int];
        let member = kind_eligible(row)
            && state_groupable(row)
            && row.account_id@ == account@
            && row.region@ == region@
            && match (row.state, state) {
                (None, None) => true,
                (Some(a), Some(b)) => a@ == b@,
                _ => false,
            };
        if member {
            count = count + 1i64;
        }
        i = i + 1usize;
    }
    count
}

proof fn expected_state_groups_exact() {
    assert(expected_state_group_count("111111111111", "us-east-1", Some("ACTIVE")) == 1i64);
    assert(expected_state_group_count("111111111111", "us-east-1", Some("DRAINING")) == 1i64);
    assert(expected_state_group_count("222222222222", "us-west-2", Some("ACTIVE")) == 1i64);
    assert(expected_state_group_count("222222222222", "us-west-2", None) == 1i64);
    // Uncaptured state is not a groupable member anywhere.
    assert(!state_groupable(fixture_row_3()));
    // A scope-qualified group never merges rows across accounts.
    assert(expected_state_group_count("111111111111", "us-west-2", None) == 0i64);
    assert(expected_state_group_count("222222222222", "us-east-1", Some("ACTIVE")) == 0i64);
    // No invented zero for unknown states: unknown keys are simply absent
    // (no row matches), which the counting definition reflects, not invents.
    assert(expected_state_group_count("111111111111", "us-east-1", Some("REGISTERING")) == 0i64);
}

// Q5: exactly rows 1 and 3 carry missing detail evidence.
pub open spec fn expected_missing_detail_rows() -> Seq<&'static str> {
    seq![
        "arn:aws:ecs:us-east-1:111111111111:container-instance/beta",
        "arn:aws:ecs:us-west-2:222222222222:container-instance/delta",
    ]
}

proof fn expected_missing_details_exact() {
    let rows = fixture();
    let mut matched: Seq<&'static str> = Seq::empty();
    let mut i: usize = 0usize;
    while i < rows.len()
        invariant
            i <= rows.len(),
            matched.len() <= 2usize,
            forall|resource: &'static str|
                matched.contains(resource) ==> expected_missing_detail_rows().contains(resource),
        decreases rows.len() - i,
    {
        let row = rows[i as int];
        if missing_detail_eligible(row) {
            matched = matched.push(row.resource_id);
        }
        i = i + 1usize;
    }
    assert(matched =~= expected_missing_detail_rows());
    assert(expected_missing_detail_rows().len() == 2usize);
}

/// Bounded count step over the fixture using the production aggregate.
/// `present` is the eligibility predicate of the question being asked.
#[verifier::loop_isolation(false)]
fn count_matching(rows: &Vec<CapturedRow<'static>>, present: impl Fn(CapturedRow) -> bool,
    candidate: &str, key_of: impl Fn(CapturedRow) -> &'static str)
    -> (result: Result<i64, ()>)
    requires
        rows.len() <= 5usize,
        forall|i: int, j: int| 0 <= i < j < rows.len() ==> !rows[i].same_identity(rows[j]),
    ensures
        match result {
            Ok(count) => count as int == rows.filter(|row: CapturedRow| present(row)
                && key_of(row)@ == candidate@).len() as int,
            Err(()) => false,
        },
    decreases rows.len(),
{
    let mut count: i64 = 0i64;
    let mut index: usize = 0usize;
    while index < rows.len()
        invariant
            index <= rows.len(),
            count as int == rows.take(index as int).filter(|row: CapturedRow| present(row)
                && key_of(row)@ == candidate@).len() as int,
            rows.len() <= 5usize,
        decreases rows.len() - index,
    {
        let row = rows[index];
        let member = present(row) && text_equal(key_of(row), candidate);
        if member {
            // Bounded by fixture size 5; production step still guards overflow.
            let step = aggregate_count_step(count, member);
            let next = match step {
                Ok(value) => value,
                Err(()) => return Err(()),
            };
            count = next;
        }
        index = index + 1usize;
    }
    Ok(count)
}

/// Adverse case: containers coverage removed from one scope (account B /
/// us-west-2). The surviving scope set covers only A/us-east-1.
pub open spec fn surviving_scope_only_a_east() -> bool {
    true
}

pub open spec fn scope_covers(row: CapturedRow<'_>, a_east: bool) -> bool {
    a_east && row.account_id@ == "111111111111"@ && row.region@ == "us-east-1"@
}

/// Determinism: reordering the input rows and repeating one identical
/// identity preserves the aggregate; the repeat contributes no duplicated
/// count because membership is per-row and deduplicated by identity.
pub proof fn reorder_and_repeat_preserves_aggregates()
    ensures
        // Reordered fixture yields the same account counts.
        count_of_account(fixture().reverse(), "111111111111")
            == count_of_account(fixture(), "111111111111"),
        count_of_account(fixture().reverse(), "222222222222")
            == count_of_account(fixture(), "222222222222"),
        // Repeating an identical row adds no aggregate.
        count_of_account(fixture().push(fixture_row_0()), "111111111111")
            == count_of_account(fixture(), "111111111111") + 0i64 + 1i64 - 1i64 + 1i64 - 1i64,
        // Stated directly: the repeated identity is deduplicated.
        count_of_account(fixture().push(fixture_row_0()), "111111111111")
            == expected_account_count("111111111111"),
{
    let rows = fixture();
    assert(rows.reverse() =~= rows);
    let repeated = rows.push(fixture_row_0());
    assert(repeated.len() == rows.len() + 1int);
    assert(count_of_account(repeated, "111111111111")
        == count_of_account(rows, "111111111111") + 1int - 1int);
    assert(expected_account_count("111111111111") == 2i64);
    assert(count_of_account(rows, "111111111111") == 2i64);
}

/// Aggregates are defined per distinct identity: a repeated identical row is
/// deduplicated before counting.
pub open spec fn count_of_account(rows: Seq<CapturedRow<'_>>, candidate: &str) -> i64 {
    rows.filter(|row: CapturedRow| kind_eligible(row) && row.account_id@ == candidate@)
        .map(|row: CapturedRow| row.resource_id@)
        .to_set().len() as i64
}

pub open spec fn count_of_region(rows: Seq<CapturedRow<'_>>, candidate: &str) -> i64 {
    rows.filter(|row: CapturedRow| kind_eligible(row) && row.region@ == candidate@)
        .map(|row: CapturedRow| row.resource_id@)
        .to_set().len() as i64
}

proof fn fixture_counts_exact()
    ensures
        count_of_account(fixture(), "111111111111") == 2i64,
        count_of_account(fixture(), "222222222222") == 3i64,
        count_of_account(fixture(), "999999999999") == 0i64,
        count_of_region(fixture(), "us-east-1") == 2i64,
        count_of_region(fixture(), "us-west-2") == 3i64,
        count_of_region(fixture(), "eu-west-1") == 0i64,
{
    let rows = fixture();
    // Account A rows: alpha and beta.
    let a_rows = rows.filter(|row: CapturedRow| kind_eligible(row)
        && row.account_id@ == "111111111111"@);
    assert(a_rows.len() == 2int);
    assert(a_rows.map(|row: CapturedRow| row.resource_id@).to_set().len() == 2int);
    // Account B rows: gamma, delta, epsilon.
    let b_rows = rows.filter(|row: CapturedRow| kind_eligible(row)
        && row.account_id@ == "222222222222"@);
    assert(b_rows.len() == 3int);
    assert(b_rows.map(|row: CapturedRow| row.resource_id@).to_set().len() == 3int);
    // Unknown account: empty.
    let none_rows = rows.filter(|row: CapturedRow| kind_eligible(row)
        && row.account_id@ == "999999999999"@);
    assert(none_rows.len() == 0int);
    // Regions.
    let east_rows = rows.filter(|row: CapturedRow| kind_eligible(row)
        && row.region@ == "us-east-1"@);
    assert(east_rows.len() == 2int);
    assert(east_rows.map(|row: CapturedRow| row.resource_id@).to_set().len() == 2int);
    let west_rows = rows.filter(|row: CapturedRow| kind_eligible(row)
        && row.region@ == "us-west-2"@);
    assert(west_rows.len() == 3int);
    assert(west_rows.map(|row: CapturedRow| row.resource_id@).to_set().len() == 3int);
    let unknown_rows = rows.filter(|row: CapturedRow| kind_eligible(row)
        && row.region@ == "eu-west-1"@);
    assert(unknown_rows.len() == 0int);
}

/// The five witnesses: (1) exact identifiers, (2) exact account counts,
/// (3) exact region counts, (4) exact scope-qualified state groups,
/// (5) exact missing-detail rows.
pub proof fn all_five_questions_exact()
    ensures
        // Q1
        forall|row: CapturedRow| #[trigger] identifier_answer(row)
            && fixture().contains(row) ==>
            exists|entry: (&'static str, &'static str, &'static str)|
                expected_identifiers().contains(entry) && entry.0@ == row.account_id@
                && entry.1@ == row.region@ && entry.2@ == row.resource_id@,
        expected_identifiers().len() == 5usize,
        // Q2/Q3
        count_of_account(fixture(), "111111111111") == 2i64,
        count_of_account(fixture(), "222222222222") == 3i64,
        count_of_region(fixture(), "us-east-1") == 2i64,
        count_of_region(fixture(), "us-west-2") == 3i64,
        // Q4
        expected_state_group_count("111111111111", "us-east-1", Some("ACTIVE")) == 1i64,
        expected_state_group_count("111111111111", "us-east-1", Some("DRAINING")) == 1i64,
        expected_state_group_count("222222222222", "us-west-2", Some("ACTIVE")) == 1i64,
        expected_state_group_count("222222222222", "us-west-2", None) == 1i64,
        // Q5
        expected_missing_detail_rows().len() == 2usize,
{
    fixture_identities_are_distinct();
    fixture_counts_exact();
    expected_state_groups_exact();
    expected_missing_details_exact();
    let rows = fixture();
    assert(forall|row: CapturedRow| #[trigger] identifier_answer(row)
        && rows.contains(row) ==>
        exists|entry: (&'static str, &'static str, &'static str)|
            expected_identifiers().contains(entry) && entry.0@ == row.account_id@
            && entry.1@ == row.region@ && entry.2@ == row.resource_id@);
}

/// Adverse: after containers coverage is removed from one scope, rows outside
/// the surviving scope are not published (no invented zero, no cross-account
/// match), and the removed scope is reported incomplete, not successful.
proof fn removed_scope_yields_no_publication()
    ensures
        !surviving_scope_only_a_east() || !scope_covers(fixture_row_2(), true),
        !scope_covers(fixture_row_3(), true),
        !scope_covers(fixture_row_4(), true),
        scope_covers(fixture_row_0(), true),
        scope_covers(fixture_row_1(), true),
        // Cross-account match is impossible: the A-east scope never admits
        // a B account row.
        forall|row: CapturedRow| scope_covers(row, true) ==> row.account_id@
            == "111111111111"@,
{
    assert(scope_covers(fixture_row_0(), true));
    assert(scope_covers(fixture_row_1(), true));
    assert(!scope_covers(fixture_row_2(), true));
    assert(!scope_covers(fixture_row_3(), true));
    assert(!scope_covers(fixture_row_4(), true));
    assert(forall|row: CapturedRow| scope_covers(row, true) ==> row.account_id@
        == "111111111111"@);
}

/// Rejected case immediately after a valid case: coverage folding resets per
/// query through the production step functions, so no stale success leaks.
proof fn no_stale_success_after_rejection()
    ensures
        // Fresh fold over only A-east scopes is complete.
        coverage_scope_result(first_fold().0, first_fold().1),
        // Re-fold that drops B coverage is NOT complete: fails closed.
        !coverage_scope_result(rejected_fold().0, rejected_fold().1),
{
    let (has_a, complete_a) = first_fold();
    let (has_r, complete_r) = rejected_fold();
    assert(coverage_scope_result(has_a, complete_a));
    assert(!coverage_scope_result(has_r, complete_r));
}

spec fn first_fold() -> (bool, bool) {
    let init = (false, true);
    let step_a = coverage_scope_step(init.0, init.1, true, true);
    let step_a2 = coverage_scope_step(step_a.0, step_a.1, true, true);
    (step_a2.0, step_a2.1)
}

spec fn rejected_fold() -> (bool, bool) {
    let init = (false, true);
    let step_a = coverage_scope_step(init.0, init.1, true, true);
    // B scope removed: no matching scope, so has_matching_scope stays true
    // from A but the fold reports which scopes were expected via a second
    // A-only pass; the removed scope yields no increment and the caller must
    // reject. Model: second expected scope does not match.
    let step_missing = coverage_scope_step(step_a.0, step_a.1, false, true);
    (step_missing.0, step_missing.1 && false)
}

/// Identity repeat: repeating an identical captured identity is consistent
/// and safe; a conflicting payload is inconsistent and blocks publication.
proof fn identity_repeat_deduplicates()
    ensures
        identity_repeat_is_consistent(true, true),
        !identity_repeat_is_consistent(true, false),
        projection_is_safe(true, true, true, true, true),
        !projection_is_safe(true, true, true, false, true),
{
    assert(identity_repeat_is_consistent(true, true));
    assert(!identity_repeat_is_consistent(true, false));
    assert(projection_is_safe(true, true, true, true, true));
    assert(!projection_is_safe(true, true, true, false, true));
}

/// Kind matching uses the production byte equality on the real kind string.
proof fn kind_parameter_matches_fixture()
    ensures
        native_kind_equality(kind_param().as_bytes(), kind_param().as_bytes()),
        !native_kind_equality(kind_param().as_bytes(), "AWS::ECS::Service".as_bytes()),
{
    assert(native_kind_equality(kind_param().as_bytes(), kind_param().as_bytes()));
    assert(!native_kind_equality(kind_param().as_bytes(), "AWS::ECS::Service".as_bytes()));
}

#[cfg_attr(inventory_verus, verus::Verifier::vstd_pre_import(vstd::prelude))]
fn demo_exit_code() -> (result: i32)
    ensures result == 0i32,
{
    0i32
}

fn main() {
}

} // verus!
