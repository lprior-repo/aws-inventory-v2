#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::waste::wother08::{
    Assessment, CheckId, Classification, Environment, InventoryCompleteness, NotAssessedReason,
    OwnerEvidence, PolicyRow, Record, StackEvidence, StackResourceInventory, StackState, assess,
};

const STACK_ID: &str = "arn:aws:cloudformation:us-east-1:123456789012:stack/sandbox/stack-001";
const RESOURCE_A: &str = "arn:aws:lambda:us-east-1:123456789012:function:sandbox-handler";
const RESOURCE_B: &str = "arn:aws:logs:us-east-1:123456789012:log-group:sandbox";
const OUTSIDE_RESOURCE: &str = "arn:aws:s3:::unrelated-bucket";
const DAY: i128 = 86_400;
const NOW: i128 = 2_000_000_000;
const RESOURCES: [&str; 2] = [RESOURCE_A, RESOURCE_B];

fn evidence(expiry: Option<i128>) -> StackEvidence {
    StackEvidence {
        environment: Some(Environment::Sandbox),
        status: Some(StackState::UpdateComplete),
        expires_at_unix_seconds: expiry,
        assessed_at_unix_seconds: Some(NOW),
        retention_protected: Some(false),
    }
}

fn record(resource_id: &str, evidence: StackEvidence) -> Record<'_> {
    Record {
        stack_id: STACK_ID,
        resource_id,
        evidence,
        inventory: StackResourceInventory {
            stack_id: STACK_ID,
            resource_ids: &RESOURCES,
            resource_evidence: InventoryCompleteness::Complete,
            owner_evidence: OwnerEvidence::Complete { exempt: false },
        },
    }
}

fn result(classification: Classification) -> Assessment<'static> {
    Assessment {
        stack_id: STACK_ID,
        check: CheckId::ExpiredSandboxStack,
        classification,
    }
}

#[test]
fn uses_the_contract_check_id_and_a_single_stack_policy() {
    assert_eq!(
        CheckId::ExpiredSandboxStack.as_str(),
        "other.expired_sandbox_stack"
    );
    assert_eq!(PolicyRow::TABLE.len(), 1);
    assert_eq!(PolicyRow::TABLE[0].check, CheckId::ExpiredSandboxStack);
}

#[test]
fn expiry_exactly_one_day_past_is_a_finding() {
    assert_eq!(
        assess(&[record(RESOURCE_A, evidence(Some(NOW - DAY)))]),
        vec![result(Classification::Finding)]
    );
}

#[test]
fn expiry_one_second_short_of_a_day_past_is_not_eligible() {
    assert!(assess(&[record(RESOURCE_A, evidence(Some(NOW - DAY + 1)))]).is_empty());
}

#[test]
fn expiry_tomorrow_is_not_eligible_and_missing_expiry_fails_closed() {
    assert!(assess(&[record(RESOURCE_A, evidence(Some(NOW + DAY)))]).is_empty());
    assert_eq!(
        assess(&[record(RESOURCE_A, evidence(None))]),
        vec![result(Classification::NotAssessed(
            NotAssessedReason::MissingExpiry
        ))]
    );
}

#[test]
fn resource_rows_for_one_stack_emit_one_unpriced_stack_finding() {
    let expired = evidence(Some(NOW - DAY));
    assert_eq!(
        assess(&[record(RESOURCE_A, expired), record(RESOURCE_B, expired)]),
        vec![result(Classification::Finding)]
    );
}

#[test]
fn incomplete_stack_or_owner_evidence_fails_closed() {
    let complete = record(RESOURCE_A, evidence(Some(NOW - DAY)));
    let mut cases = Vec::new();

    let mut missing_resources = complete;
    missing_resources.inventory.resource_evidence = InventoryCompleteness::Missing;
    cases.push((
        missing_resources,
        NotAssessedReason::MissingStackResourceInventory,
    ));

    let mut incomplete_resources = complete;
    incomplete_resources.inventory.resource_evidence = InventoryCompleteness::Incomplete;
    cases.push((
        incomplete_resources,
        NotAssessedReason::IncompleteStackResourceInventory,
    ));

    let mut missing_owner = complete;
    missing_owner.inventory.owner_evidence = OwnerEvidence::Missing;
    cases.push((missing_owner, NotAssessedReason::MissingStackOwnerEvidence));

    let mut incomplete_owner = complete;
    incomplete_owner.inventory.owner_evidence = OwnerEvidence::Incomplete;
    cases.push((
        incomplete_owner,
        NotAssessedReason::IncompleteStackOwnerInventory,
    ));

    let mut exempt_owner = complete;
    exempt_owner.inventory.owner_evidence = OwnerEvidence::Complete { exempt: true };
    cases.push((exempt_owner, NotAssessedReason::OwnerExempt));

    for (record, reason) in cases {
        assert_eq!(
            assess(&[record]),
            vec![result(Classification::NotAssessed(reason))]
        );
    }
}

#[test]
fn protection_and_stack_state_are_respected() {
    let mut protected = record(RESOURCE_A, evidence(Some(NOW - DAY)));
    protected.evidence.retention_protected = Some(true);
    assert_eq!(assess(&[protected]), vec![result(Classification::Retained)]);

    let mut unknown_protection = protected;
    unknown_protection.evidence.retention_protected = None;
    assert_eq!(
        assess(&[unknown_protection]),
        vec![result(Classification::NotAssessed(
            NotAssessedReason::MissingProtection
        ))]
    );

    let mut active = record(RESOURCE_A, evidence(Some(NOW - DAY)));
    active.evidence.status = Some(StackState::InProgress);
    assert!(assess(&[active]).is_empty());

    let mut deleted = record(RESOURCE_A, evidence(Some(NOW - DAY)));
    deleted.evidence.status = Some(StackState::Deleted);
    assert!(assess(&[deleted]).is_empty());
}

#[test]
fn conflicting_stack_evidence_is_not_arbitrarily_selected() {
    let expired = record(RESOURCE_A, evidence(Some(NOW - DAY)));
    let future = record(RESOURCE_B, evidence(Some(NOW + DAY)));
    assert_eq!(
        assess(&[expired, future]),
        vec![result(Classification::NotAssessed(
            NotAssessedReason::ConflictingEvidence
        ))]
    );
}

#[test]
fn disagreeing_stack_inventory_is_conflicting_evidence() {
    let expired = record(RESOURCE_A, evidence(Some(NOW - DAY)));
    let mut exempt = record(RESOURCE_B, evidence(Some(NOW - DAY)));
    exempt.inventory.owner_evidence = OwnerEvidence::Complete { exempt: true };
    assert_eq!(
        assess(&[expired, exempt]),
        vec![result(Classification::NotAssessed(
            NotAssessedReason::ConflictingEvidence
        ))]
    );
}

#[test]
fn records_naming_different_stacks_conflict() {
    let expired = record(RESOURCE_A, evidence(Some(NOW - DAY)));
    let mut other_stack = record(RESOURCE_B, evidence(Some(NOW - DAY)));
    other_stack.inventory.stack_id =
        "arn:aws:cloudformation:us-east-1:123456789012:stack/other/stack-002";
    assert_eq!(
        assess(&[expired, other_stack]),
        vec![result(Classification::NotAssessed(
            NotAssessedReason::ConflictingEvidence
        ))]
    );
}

#[test]
fn records_assessed_at_different_times_conflict() {
    let expired = record(RESOURCE_A, evidence(Some(NOW - DAY)));
    let mut later_assessment = record(RESOURCE_B, evidence(Some(NOW - DAY)));
    later_assessment.evidence.assessed_at_unix_seconds = Some(NOW + 1);
    assert_eq!(
        assess(&[expired, later_assessment]),
        vec![result(Classification::NotAssessed(
            NotAssessedReason::ConflictingEvidence
        ))]
    );
}

#[test]
fn records_with_different_resource_lists_conflict() {
    let mut narrow = record(RESOURCE_A, evidence(Some(NOW - DAY)));
    narrow.inventory.resource_ids = &[RESOURCE_A];
    let wide = record(RESOURCE_A, evidence(Some(NOW - DAY)));
    assert_eq!(
        assess(&[narrow, wide]),
        vec![result(Classification::NotAssessed(
            NotAssessedReason::ConflictingEvidence
        ))]
    );
}

#[test]
fn records_differing_in_retention_protection_conflict_in_either_order() {
    let unprotected = record(RESOURCE_A, evidence(Some(NOW - DAY)));
    let mut protected = record(RESOURCE_B, evidence(Some(NOW - DAY)));
    protected.evidence.retention_protected = Some(true);
    for records in [
        [unprotected.clone(), protected.clone()],
        [protected, unprotected],
    ] {
        assert_eq!(
            assess(&records),
            vec![result(Classification::NotAssessed(
                NotAssessedReason::ConflictingEvidence
            ))]
        );
    }
}

#[test]
fn records_differing_in_stack_state_conflict_in_either_order() {
    let complete = record(RESOURCE_A, evidence(Some(NOW - DAY)));
    let mut in_progress = record(RESOURCE_B, evidence(Some(NOW - DAY)));
    in_progress.evidence.status = Some(StackState::InProgress);
    for records in [
        [complete.clone(), in_progress.clone()],
        [in_progress, complete],
    ] {
        assert_eq!(
            assess(&records),
            vec![result(Classification::NotAssessed(
                NotAssessedReason::ConflictingEvidence
            ))]
        );
    }
}

#[test]
fn distinct_terminal_states_conflict_in_either_order() {
    let create_complete = {
        let mut r = record(RESOURCE_A, evidence(Some(NOW - DAY)));
        r.evidence.status = Some(StackState::CreateComplete);
        r
    };
    let update_complete = record(RESOURCE_B, evidence(Some(NOW - DAY)));
    for records in [
        [create_complete.clone(), update_complete.clone()],
        [update_complete, create_complete],
    ] {
        assert_eq!(
            assess(&records),
            vec![result(Classification::NotAssessed(
                NotAssessedReason::ConflictingEvidence
            ))]
        );
    }
}

#[test]
fn distinct_full_resource_lists_conflict_in_either_order() {
    let listed = record(RESOURCE_A, evidence(Some(NOW - DAY)));
    let mut other_list = record(RESOURCE_B, evidence(Some(NOW - DAY)));
    other_list.inventory.resource_ids = &[RESOURCE_A, OUTSIDE_RESOURCE];
    for records in [[listed.clone(), other_list.clone()], [other_list, listed]] {
        assert_eq!(
            assess(&records),
            vec![result(Classification::NotAssessed(
                NotAssessedReason::ConflictingEvidence
            ))]
        );
    }
}

#[test]
fn inventory_for_another_stack_or_unlisted_resource_fails_closed() {
    let mut wrong_stack = record(RESOURCE_A, evidence(Some(NOW - DAY)));
    wrong_stack.inventory.stack_id =
        "arn:aws:cloudformation:us-east-1:123456789012:stack/other/stack-002";
    assert_eq!(
        assess(&[wrong_stack]),
        vec![result(Classification::NotAssessed(
            NotAssessedReason::WrongScope
        ))]
    );

    let mut unlisted_resource = record(RESOURCE_A, evidence(Some(NOW - DAY)));
    unlisted_resource.inventory.resource_ids = &[RESOURCE_B];
    assert_eq!(
        assess(&[unlisted_resource]),
        vec![result(Classification::NotAssessed(
            NotAssessedReason::WrongScope
        ))]
    );
}

#[test]
fn resource_outside_the_stack_inventory_fails_the_whole_stack() {
    let expired = evidence(Some(NOW - DAY));
    assert_eq!(
        assess(&[
            record(RESOURCE_A, expired),
            record(OUTSIDE_RESOURCE, expired)
        ]),
        vec![result(Classification::NotAssessed(
            NotAssessedReason::WrongScope
        ))]
    );
}

#[test]
fn conflicting_records_that_are_all_not_eligible_stay_silent() {
    let future = record(RESOURCE_A, evidence(Some(NOW + DAY)));
    let later = record(RESOURCE_B, evidence(Some(NOW + 2 * DAY)));
    assert!(assess(&[future, later]).is_empty());

    let mut production = record(RESOURCE_B, evidence(Some(NOW - DAY)));
    production.evidence.environment = Some(Environment::Production);
    let future_sandbox = record(RESOURCE_A, evidence(Some(NOW + DAY)));
    assert!(assess(&[future_sandbox, production]).is_empty());
}

#[test]
fn actionable_record_later_in_the_group_still_makes_the_conflict_reported() {
    let future = record(RESOURCE_A, evidence(Some(NOW + DAY)));
    let expired = record(RESOURCE_B, evidence(Some(NOW - DAY)));
    assert_eq!(
        assess(&[future, expired]),
        vec![result(Classification::NotAssessed(
            NotAssessedReason::ConflictingEvidence
        ))]
    );

    let mut production = record(RESOURCE_A, evidence(Some(NOW - DAY)));
    production.evidence.environment = Some(Environment::Production);
    let expired_sandbox = record(RESOURCE_B, evidence(Some(NOW - DAY)));
    assert_eq!(
        assess(&[production, expired_sandbox]),
        vec![result(Classification::NotAssessed(
            NotAssessedReason::ConflictingEvidence
        ))]
    );
}

#[test]
fn unassessable_record_makes_the_conflict_reported() {
    let missing_expiry = record(RESOURCE_A, evidence(None));
    let future = record(RESOURCE_B, evidence(Some(NOW + DAY)));
    assert_eq!(
        assess(&[missing_expiry, future]),
        vec![result(Classification::NotAssessed(
            NotAssessedReason::ConflictingEvidence
        ))]
    );

    let future = record(RESOURCE_A, evidence(Some(NOW + DAY)));
    let missing_expiry = record(RESOURCE_B, evidence(None));
    assert_eq!(
        assess(&[future, missing_expiry]),
        vec![result(Classification::NotAssessed(
            NotAssessedReason::ConflictingEvidence
        ))]
    );

    let mut no_status = record(RESOURCE_A, evidence(Some(NOW + DAY)));
    no_status.evidence.status = None;
    let future = record(RESOURCE_B, evidence(Some(NOW + DAY)));
    assert_eq!(
        assess(&[no_status, future]),
        vec![result(Classification::NotAssessed(
            NotAssessedReason::ConflictingEvidence
        ))]
    );
}

#[test]
fn two_expired_stacks_in_one_call_are_assessed_separately() {
    const OTHER_STACK: &str =
        "arn:aws:cloudformation:us-east-1:123456789012:stack/sandbox/stack-002";
    let first = record(RESOURCE_A, evidence(Some(NOW - DAY)));
    let mut second = record(RESOURCE_A, evidence(Some(NOW - DAY)));
    second.stack_id = OTHER_STACK;
    second.inventory.stack_id = OTHER_STACK;

    let out = assess(&[first, second]);
    assert_eq!(out.len(), 2);
    assert!(out.contains(&result(Classification::Finding)));
    assert!(out.contains(&Assessment {
        stack_id: OTHER_STACK,
        check: CheckId::ExpiredSandboxStack,
        classification: Classification::Finding,
    }));
}

#[test]
fn missing_status_fails_closed_even_when_expired() {
    let mut no_status = record(RESOURCE_A, evidence(Some(NOW - DAY)));
    no_status.evidence.status = None;
    assert_eq!(
        assess(&[no_status]),
        vec![result(Classification::NotAssessed(
            NotAssessedReason::MissingStatus
        ))]
    );
}

#[test]
fn production_stacks_are_never_eligible() {
    let mut production = record(RESOURCE_A, evidence(Some(NOW - DAY)));
    production.evidence.environment = Some(Environment::Production);
    assert!(assess(&[production]).is_empty());
}

#[test]
fn every_terminal_stack_state_is_assessed() {
    let terminal = [
        StackState::CreateComplete,
        StackState::UpdateComplete,
        StackState::RollbackComplete,
        StackState::UpdateRollbackComplete,
        StackState::CreateFailed,
        StackState::RollbackFailed,
        StackState::UpdateFailed,
    ];
    for status in terminal {
        let mut expired = record(RESOURCE_A, evidence(Some(NOW - DAY)));
        expired.evidence.status = Some(status);
        assert_eq!(
            assess(&[expired]),
            vec![result(Classification::Finding)],
            "{status:?}"
        );
    }
}

#[test]
fn missing_environment_tag_or_assessment_time_fails_closed() {
    let mut no_environment = record(RESOURCE_A, evidence(Some(NOW - DAY)));
    no_environment.evidence.environment = None;
    assert_eq!(
        assess(&[no_environment]),
        vec![result(Classification::NotAssessed(
            NotAssessedReason::MissingEnvironmentTag
        ))]
    );

    let mut no_assessment_time = record(RESOURCE_A, evidence(Some(NOW - DAY)));
    no_assessment_time.evidence.assessed_at_unix_seconds = None;
    assert_eq!(
        assess(&[no_assessment_time]),
        vec![result(Classification::NotAssessed(
            NotAssessedReason::MissingAssessmentTime
        ))]
    );
}

#[test]
fn assessment_time_that_underflows_the_cutoff_fails_closed() {
    let mut extreme = record(RESOURCE_A, evidence(Some(i128::MIN)));
    extreme.evidence.assessed_at_unix_seconds = Some(i128::MIN);
    assert_eq!(
        assess(&[extreme]),
        vec![result(Classification::NotAssessed(
            NotAssessedReason::InvalidAssessmentTime
        ))]
    );
}

#[test]
fn over_limit_stack_batch_returns_no_partial_assessments() {
    let records = vec![
        record(RESOURCE_A, evidence(Some(NOW)));
        inventory_assessment::waste::batch::MAX_BATCH_ROWS + 1
    ];
    assert!(inventory_assessment::waste::wother08::try_assess(&records).is_err());
    assert!(assess(&records).is_empty());
}
