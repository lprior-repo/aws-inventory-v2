use inventory_assessment::iac::cloudformation_ingest::{
    CloudFormationIngestError, CloudFormationSnapshotPageSet, PageTerminalEvidence,
    SnapshotPageEvidence,
};
use inventory_assessment::iac::cloudformation_stack::{CapturedField, StackStatus};
use inventory_core::inventory::{Region, ScopeOutcome};
use serde_json::{Value, json};
use std::error::Error;

type TestResult = Result<(), Box<dyn Error>>;

const REGION_NAME: &str = "us-east-1";
const FIRST_STACK_ID: &str = "arn:aws:cloudformation:us-east-1:111122223333:stack/payments-api/9f4a2d10-8b31-4b65-a14d-732f1e6c0a12";
const SECOND_STACK_ID: &str = "arn:aws:cloudformation:us-east-1:111122223333:stack/payments-database/2c781b44-65ea-4e13-8a52-9d4bf6c16307";

fn region() -> Result<Region, Box<dyn Error>> {
    Ok(Region::parse(REGION_NAME)?)
}

fn page(stack_id: &str, stack_name: &str, status: &str, next_token: Option<&str>) -> Value {
    let mut response = json!({
        "StackSummaries": [{
            "StackId": stack_id,
            "StackName": stack_name,
            "CreationTime": "2025-03-14T09:26:53Z",
            "StackStatus": status,
            "StackStatusReason": "Captured from the CloudFormation ListStacks response"
        }]
    });
    if let Some(token) = next_token {
        response["NextToken"] = Value::String(token.to_owned());
    }
    response
}

#[test]
fn absent_capture_is_unobserved_but_an_explicitly_empty_capture_is_invalid() -> TestResult {
    let absent = CloudFormationSnapshotPageSet::from_evidence(region()?, None)?;
    assert_eq!(absent.coverage(), ScopeOutcome::Unobserved);
    assert_eq!(absent.evidence_count(), 0);
    assert_eq!(absent.stacks().count(), 0);
    assert!(matches!(
        CloudFormationSnapshotPageSet::from_evidence(region()?, Some(&[])),
        Err(CloudFormationIngestError::EmptyPageSet)
    ));
    Ok(())
}

#[test]
fn successful_multi_page_snapshot_has_complete_regional_coverage() -> TestResult {
    let first_response = page(
        FIRST_STACK_ID,
        "payments-api",
        "UPDATE_IN_PROGRESS",
        Some("page-cursor-2"),
    );
    let second_response = page(
        SECOND_STACK_ID,
        "payments-database",
        "CREATE_COMPLETE",
        None,
    );
    let evidence = [
        SnapshotPageEvidence::Succeeded {
            request_token: None,
            response: &first_response,
            terminal: PageTerminalEvidence::MorePages,
        },
        SnapshotPageEvidence::Succeeded {
            request_token: Some("page-cursor-2"),
            response: &second_response,
            terminal: PageTerminalEvidence::Terminal,
        },
    ];

    let snapshot = CloudFormationSnapshotPageSet::from_evidence(region()?, Some(&evidence))?;

    assert_eq!(snapshot.region().as_str(), REGION_NAME);
    assert_eq!(snapshot.coverage(), ScopeOutcome::Complete);
    assert_eq!(snapshot.evidence_count(), 2);
    assert_eq!(snapshot.terminal_page(), Some(1));
    assert_eq!(snapshot.failed_page(), None);
    assert_eq!(snapshot.pages().len(), 2);
    assert_eq!(snapshot.pages()[0].next_token(), Some("page-cursor-2"));
    assert_eq!(snapshot.pages()[1].next_token(), None);

    let mut stacks = snapshot.stacks();
    assert_eq!(
        stacks.next().map(|stack| (
            stack.stack_id().as_str(),
            stack.region().as_str(),
            stack.status(),
            stack.evidence().stack_id(),
            stack.evidence().status(),
        )),
        Some((
            FIRST_STACK_ID,
            REGION_NAME,
            &StackStatus::UpdateInProgress,
            CapturedField::Present,
            CapturedField::Present,
        )),
    );
    assert_eq!(
        stacks
            .next()
            .map(|stack| (stack.stack_id().as_str(), stack.region().as_str())),
        Some((SECOND_STACK_ID, REGION_NAME)),
    );
    assert_eq!(stacks.next(), None);
    Ok(())
}

#[test]
fn duplicate_stack_records_across_pages_keep_multiplicity_and_order() -> TestResult {
    let first_response = page(
        FIRST_STACK_ID,
        "payments-api",
        "CREATE_COMPLETE",
        Some("page-cursor-2"),
    );
    let second_response = page(
        FIRST_STACK_ID,
        "payments-api",
        "UPDATE_COMPLETE",
        None,
    );
    let evidence = [
        SnapshotPageEvidence::Succeeded {
            request_token: None,
            response: &first_response,
            terminal: PageTerminalEvidence::MorePages,
        },
        SnapshotPageEvidence::Succeeded {
            request_token: Some("page-cursor-2"),
            response: &second_response,
            terminal: PageTerminalEvidence::Terminal,
        },
    ];

    let snapshot = CloudFormationSnapshotPageSet::from_evidence(region()?, Some(&evidence))?;

    assert_eq!(snapshot.coverage(), ScopeOutcome::Complete);
    assert_eq!(snapshot.pages().len(), 2);
    assert_eq!(
        snapshot
            .stacks()
            .map(|stack| (stack.stack_id().as_str(), stack.status()))
            .collect::<Vec<_>>(),
        vec![
            (FIRST_STACK_ID, &StackStatus::CreateComplete),
            (FIRST_STACK_ID, &StackStatus::UpdateComplete),
        ],
    );
    assert_eq!(snapshot.terminal_page(), Some(1));
    assert_eq!(snapshot.failed_page(), None);
    Ok(())
}

#[test]
fn failed_followup_keeps_the_successful_page_and_its_cursor_without_complete_coverage() -> TestResult
{
    let previously_complete_response =
        page(FIRST_STACK_ID, "payments-api", "CREATE_COMPLETE", None);
    let previously_complete_evidence = [SnapshotPageEvidence::Succeeded {
        request_token: None,
        response: &previously_complete_response,
        terminal: PageTerminalEvidence::Terminal,
    }];
    let previously_complete = CloudFormationSnapshotPageSet::from_evidence(
        region()?,
        Some(&previously_complete_evidence),
    )?;
    assert_eq!(previously_complete.coverage(), ScopeOutcome::Complete);

    let first_response = page(
        FIRST_STACK_ID,
        "payments-api",
        "UPDATE_IN_PROGRESS",
        Some("page-cursor-2"),
    );
    let evidence = [
        SnapshotPageEvidence::Succeeded {
            request_token: None,
            response: &first_response,
            terminal: PageTerminalEvidence::MorePages,
        },
        SnapshotPageEvidence::Failed {
            request_token: Some("page-cursor-2"),
        },
    ];
    let failed = CloudFormationSnapshotPageSet::from_evidence(region()?, Some(&evidence))?;

    assert_eq!(failed.region().as_str(), REGION_NAME);
    assert_eq!(failed.coverage(), ScopeOutcome::Failed);
    assert_eq!(failed.evidence_count(), 2);
    assert_eq!(failed.failed_page(), Some(1));
    assert_eq!(failed.terminal_page(), None);
    assert_eq!(failed.pages().len(), 1);
    assert_eq!(failed.pages()[0].next_token(), Some("page-cursor-2"));
    let mut stacks = failed.stacks();
    assert_eq!(
        stacks.next().map(|stack| (
            stack.stack_id().as_str(),
            stack.region().as_str(),
            stack.status(),
            stack.evidence().stack_id(),
            stack.evidence().status(),
        )),
        Some((
            FIRST_STACK_ID,
            REGION_NAME,
            &StackStatus::UpdateInProgress,
            CapturedField::Present,
            CapturedField::Present,
        )),
    );
    assert_eq!(stacks.next(), None);
    assert_eq!(previously_complete.coverage(), ScopeOutcome::Complete);
    assert_eq!(previously_complete.stacks().count(), 1);
    Ok(())
}

#[test]
fn successful_followup_rejects_a_mismatched_request_cursor() -> TestResult {
    let first_response = page(
        FIRST_STACK_ID,
        "payments-api",
        "UPDATE_IN_PROGRESS",
        Some("page-cursor-2"),
    );
    let second_response = page(
        SECOND_STACK_ID,
        "payments-database",
        "CREATE_COMPLETE",
        None,
    );
    let evidence = [
        SnapshotPageEvidence::Succeeded {
            request_token: None,
            response: &first_response,
            terminal: PageTerminalEvidence::MorePages,
        },
        SnapshotPageEvidence::Succeeded {
            request_token: Some("wrong-cursor"),
            response: &second_response,
            terminal: PageTerminalEvidence::Terminal,
        },
    ];

    assert!(matches!(
        CloudFormationSnapshotPageSet::from_evidence(region()?, Some(&evidence)),
        Err(CloudFormationIngestError::RequestTokenMismatch)
    ));
    Ok(())
}
