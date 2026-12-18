use super::{
    CloudFormationIngestError, CloudFormationSnapshotPageSet, PageTerminalEvidence,
    SnapshotPageEvidence, MAX_CLOUDFORMATION_SNAPSHOT_PAGES,
};
use super::super::cloudformation_stack::StackStatus;
use inventory_core::inventory::{Region, ScopeOutcome};
use serde_json::{Value, json};

const FIRST_STACK_ID: &str = "arn:aws:cloudformation:us-east-1:000000000000:stack/first/id";
const SECOND_STACK_ID: &str = "arn:aws:cloudformation:us-east-1:000000000000:stack/second/id";

fn region() -> Result<Region, Box<dyn std::error::Error>> {
    Ok(Region::parse("us-east-1")?)
}

fn response(stack_id: &str, next_token: Option<&str>) -> Value {
    response_with_status(stack_id, "CREATE_COMPLETE", next_token)
}

fn response_with_status(stack_id: &str, status: &str, next_token: Option<&str>) -> Value {
    let mut value = json!({
        "StackSummaries": [{
            "StackId": stack_id,
            "StackStatus": status
        }]
    });
    if let Some(token) = next_token {
        value["NextToken"] = Value::String(token.to_owned());
    }
    value
}

#[test]
fn absent_snapshot_evidence_is_unobserved() -> Result<(), Box<dyn std::error::Error>> {
    let page_set = CloudFormationSnapshotPageSet::from_evidence(region()?, None)?;

    assert_eq!(page_set.coverage(), ScopeOutcome::Unobserved);
    assert_eq!(page_set.evidence_count(), 0);
    assert_eq!(page_set.failed_page(), None);
    assert_eq!(page_set.terminal_page(), None);
    assert!(page_set.pages().is_empty());
    assert_eq!(page_set.stacks().count(), 0);
    Ok(())
}

#[test]
fn terminal_snapshot_page_is_parsed_as_complete_coverage(
) -> Result<(), Box<dyn std::error::Error>> {
    let response = response(FIRST_STACK_ID, None);
    let evidence = [SnapshotPageEvidence::Succeeded {
        request_token: None,
        response: &response,
        terminal: PageTerminalEvidence::Terminal,
    }];
    let page_set = CloudFormationSnapshotPageSet::from_evidence(region()?, Some(&evidence))?;

    assert_eq!(page_set.coverage(), ScopeOutcome::Complete);
    assert_eq!(page_set.evidence_count(), 1);
    assert_eq!(page_set.terminal_page(), Some(0));
    assert_eq!(page_set.failed_page(), None);
    assert_eq!(page_set.pages().len(), 1);
    assert_eq!(page_set.pages()[0].next_token(), None);
    assert_eq!(page_set.stacks().count(), 1);
    assert_eq!(
        page_set.stacks().next().map(|stack| stack.stack_id().as_str()),
        Some(FIRST_STACK_ID)
    );
    Ok(())
}

#[test]
fn failed_followup_retains_successful_stacks_without_reusing_complete_coverage(
) -> Result<(), Box<dyn std::error::Error>> {
    let complete_response = response_with_status(FIRST_STACK_ID, "CREATE_COMPLETE", None);
    let complete_evidence = [SnapshotPageEvidence::Succeeded {
        request_token: None,
        response: &complete_response,
        terminal: PageTerminalEvidence::Terminal,
    }];
    let complete =
        CloudFormationSnapshotPageSet::from_evidence(region()?, Some(&complete_evidence))?;
    assert_eq!(complete.coverage(), ScopeOutcome::Complete);
    assert_eq!(complete.stacks().count(), 1);
    assert_eq!(
        complete
            .stacks()
            .next()
            .map(|stack| stack.stack_id().as_str()),
        Some(FIRST_STACK_ID)
    );
    assert_eq!(
        complete.stacks().next().map(|stack| {
            (
                stack.stack_id().as_str(),
                stack.stack_id().as_str().split('/').nth(1),
                stack.status().clone(),
            )
        }),
        Some((
            FIRST_STACK_ID,
            Some("first"),
            StackStatus::CreateComplete
        ))
    );

    let first_response = response_with_status(FIRST_STACK_ID, "UPDATE_IN_PROGRESS", Some("page-2"));
    let second_response = response_with_status(SECOND_STACK_ID, "DELETE_FAILED", Some("page-3"));
    let failed_evidence = [
        SnapshotPageEvidence::Succeeded {
            request_token: None,
            response: &first_response,
            terminal: PageTerminalEvidence::MorePages,
        },
        SnapshotPageEvidence::Succeeded {
            request_token: Some("page-2"),
            response: &second_response,
            terminal: PageTerminalEvidence::MorePages,
        },
        SnapshotPageEvidence::Failed {
            request_token: Some("page-3"),
        },
    ];
    let failed =
        CloudFormationSnapshotPageSet::from_evidence(region()?, Some(&failed_evidence))?;

    assert_eq!(failed.coverage(), ScopeOutcome::Failed);
    assert_eq!(failed.evidence_count(), 3);
    assert_eq!(failed.failed_page(), Some(2));
    assert_eq!(failed.terminal_page(), None);
    assert_eq!(failed.pages().len(), 2);
    let mut failed_stacks = failed.stacks();
    assert_eq!(
        failed_stacks.next().map(|stack| {
            (
                stack.stack_id().as_str(),
                stack.stack_id().as_str().split('/').nth(1),
                stack.status().clone(),
            )
        }),
        Some((
            FIRST_STACK_ID,
            Some("first"),
            StackStatus::UpdateInProgress
        ))
    );
    assert_eq!(
        failed_stacks.next().map(|stack| {
            (
                stack.stack_id().as_str(),
                stack.stack_id().as_str().split('/').nth(1),
                stack.status().clone(),
            )
        }),
        Some((
            SECOND_STACK_ID,
            Some("second"),
            StackStatus::DeleteFailed
        ))
    );
    assert_eq!(failed_stacks.next(), None);
    assert_eq!(complete.coverage(), ScopeOutcome::Complete);
    assert_eq!(complete.stacks().count(), 1);
    assert_eq!(
        complete.stacks().next().map(|stack| {
            (
                stack.stack_id().as_str(),
                stack.stack_id().as_str().split('/').nth(1),
                stack.status().clone(),
            )
        }),
        Some((
            FIRST_STACK_ID,
            Some("first"),
            StackStatus::CreateComplete
        ))
    );
    Ok(())
}

#[test]
fn successful_pages_follow_tokens_and_preserve_record_order(
) -> Result<(), Box<dyn std::error::Error>> {
    let first_response = response(FIRST_STACK_ID, Some("page-2"));
    let second_response = response(SECOND_STACK_ID, None);
    let evidence = [
        SnapshotPageEvidence::Succeeded {
            request_token: None,
            response: &first_response,
            terminal: PageTerminalEvidence::MorePages,
        },
        SnapshotPageEvidence::Succeeded {
            request_token: Some("page-2"),
            response: &second_response,
            terminal: PageTerminalEvidence::Terminal,
        },
    ];
    let page_set = CloudFormationSnapshotPageSet::from_evidence(region()?, Some(&evidence))?;
    let mut stacks = page_set.stacks();

    assert_eq!(page_set.coverage(), ScopeOutcome::Complete);
    assert_eq!(page_set.evidence_count(), 2);
    assert_eq!(page_set.terminal_page(), Some(1));
    assert_eq!(page_set.pages().len(), 2);
    assert_eq!(page_set.pages()[0].next_token(), Some("page-2"));
    assert_eq!(page_set.pages()[1].next_token(), None);
    assert_eq!(stacks.next().map(|stack| stack.stack_id().as_str()), Some(FIRST_STACK_ID));
    assert_eq!(stacks.next().map(|stack| stack.stack_id().as_str()), Some(SECOND_STACK_ID));
    assert_eq!(stacks.next(), None);
    Ok(())
}

#[test]
fn successful_nonterminal_page_reports_partial_coverage(
) -> Result<(), Box<dyn std::error::Error>> {
    let response = response(FIRST_STACK_ID, Some("page-2"));
    let evidence = [SnapshotPageEvidence::Succeeded {
        request_token: None,
        response: &response,
        terminal: PageTerminalEvidence::MorePages,
    }];
    let page_set = CloudFormationSnapshotPageSet::from_evidence(region()?, Some(&evidence))?;

    assert_eq!(page_set.coverage(), ScopeOutcome::Partial);
    assert_eq!(page_set.evidence_count(), 1);
    assert_eq!(page_set.terminal_page(), None);
    assert_eq!(page_set.failed_page(), None);
    assert_eq!(page_set.pages().len(), 1);
    assert_eq!(page_set.pages()[0].next_token(), Some("page-2"));
    assert_eq!(
        page_set.stacks().next().map(|stack| stack.stack_id().as_str()),
        Some(FIRST_STACK_ID)
    );
    Ok(())
}

#[test]
fn second_successful_page_must_use_the_previous_response_token(
) -> Result<(), Box<dyn std::error::Error>> {
    let first_response = response(FIRST_STACK_ID, Some("page-2"));
    let second_response = response(SECOND_STACK_ID, None);
    let evidence = [
        SnapshotPageEvidence::Succeeded {
            request_token: None,
            response: &first_response,
            terminal: PageTerminalEvidence::MorePages,
        },
        SnapshotPageEvidence::Succeeded {
            request_token: Some("wrong-page"),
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

#[test]
fn caller_terminal_claim_must_match_the_parsed_next_token(
) -> Result<(), Box<dyn std::error::Error>> {
    let response = response(FIRST_STACK_ID, Some("page-2"));
    let evidence = [SnapshotPageEvidence::Succeeded {
        request_token: None,
        response: &response,
        terminal: PageTerminalEvidence::Terminal,
    }];

    assert!(matches!(
        CloudFormationSnapshotPageSet::from_evidence(region()?, Some(&evidence)),
        Err(CloudFormationIngestError::TerminalEvidenceMismatch)
    ));
    Ok(())
}

#[test]
fn page_limit_accepts_1024_valid_pages_and_rejects_1025_evidence_entries(
) -> Result<(), Box<dyn std::error::Error>> {
    let tokens: Vec<String> = (0..MAX_CLOUDFORMATION_SNAPSHOT_PAGES - 1)
        .map(|index| format!("page-{index}"))
        .collect();
    let responses: Vec<Value> = (0..MAX_CLOUDFORMATION_SNAPSHOT_PAGES)
        .map(|index| {
            let mut value = json!({"StackSummaries": []});
            if let Some(token) = tokens.get(index) {
                value["NextToken"] = Value::String(token.clone());
            }
            value
        })
        .collect();
    let evidence: Vec<SnapshotPageEvidence<'_>> = responses
        .iter()
        .enumerate()
        .map(|(index, response)| SnapshotPageEvidence::Succeeded {
            request_token: index
                .checked_sub(1)
                .and_then(|previous| tokens.get(previous).map(String::as_str)),
            response,
            terminal: if index == MAX_CLOUDFORMATION_SNAPSHOT_PAGES - 1 {
                PageTerminalEvidence::Terminal
            } else {
                PageTerminalEvidence::MorePages
            },
        })
        .collect();
    let page_set = CloudFormationSnapshotPageSet::from_evidence(region()?, Some(&evidence))?;

    assert_eq!(page_set.evidence_count(), MAX_CLOUDFORMATION_SNAPSHOT_PAGES);
    assert_eq!(page_set.pages().len(), MAX_CLOUDFORMATION_SNAPSHOT_PAGES);
    assert_eq!(page_set.terminal_page(), Some(MAX_CLOUDFORMATION_SNAPSHOT_PAGES - 1));
    assert_eq!(page_set.coverage(), ScopeOutcome::Complete);

    let oversized: Vec<SnapshotPageEvidence<'_>> = (0..=MAX_CLOUDFORMATION_SNAPSHOT_PAGES)
        .map(|_| SnapshotPageEvidence::Failed {
            request_token: None,
        })
        .collect();
    assert!(matches!(
        CloudFormationSnapshotPageSet::from_evidence(region()?, Some(&oversized)),
        Err(CloudFormationIngestError::TooManyPages)
    ));
    Ok(())
}
