use super::{
    CloudFormationIngestError, CloudFormationSnapshotPageSet, PageTerminalEvidence,
    SnapshotPageEvidence, page_count_within_limit, page_set_coverage,
};
use inventory_core::inventory::{Region, ScopeOutcome};

#[kani::proof]
#[kani::unwind(4)]
fn absent_cloudformation_evidence_is_unobserved() {
    let region = Region::parse("us-east-1");
    assert!(region.is_ok());
    let Ok(region) = region else { return };
    let result = CloudFormationSnapshotPageSet::from_evidence(region, None);
    assert!(result.is_ok());
    let Ok(page_set) = result else { return };
    assert_eq!(page_set.coverage(), ScopeOutcome::Unobserved);
    assert_eq!(page_set.evidence_count(), 0);
    assert_eq!(page_set.failed_page(), None);
    assert_eq!(page_set.terminal_page(), None);
    assert!(page_set.pages().is_empty());
    assert_eq!(page_set.stacks().count(), 0);
    kani::cover!(page_set.coverage() == ScopeOutcome::Unobserved);
}

#[kani::proof]
#[kani::unwind(4)]
fn explicitly_empty_cloudformation_evidence_is_rejected() {
    let region = Region::parse("us-east-1");
    assert!(region.is_ok());
    let Ok(region) = region else { return };
    let result = CloudFormationSnapshotPageSet::from_evidence(region, Some(&[]));
    assert!(matches!(
        result,
        Err(CloudFormationIngestError::EmptyPageSet)
    ));
    kani::cover!(matches!(
        result,
        Err(CloudFormationIngestError::EmptyPageSet)
    ));
}

#[kani::proof]
#[kani::unwind(4)]
fn invalid_snapshot_page_is_rejected_by_the_stack_parser_boundary() {
    let region = Region::parse("us-east-1");
    assert!(region.is_ok());
    let Ok(region) = region else { return };
    let response = serde_json::Value::Null;
    let evidence = [SnapshotPageEvidence::Succeeded {
        request_token: None,
        response: &response,
        terminal: PageTerminalEvidence::Terminal,
    }];
    let result = CloudFormationSnapshotPageSet::from_evidence(region, Some(&evidence));
    assert!(matches!(
        result,
        Err(CloudFormationIngestError::InvalidPage { page: 0, .. })
    ));
    kani::cover!(matches!(
        result,
        Err(CloudFormationIngestError::InvalidPage { page: 0, .. })
    ));
}

#[kani::proof]
#[kani::unwind(128)]
fn parsed_stack_is_retained_when_the_next_page_fails() {
    const STACK_ID: &str = "arn:aws:cloudformation:us-east-1:000000000000:stack/app/id";
    let region = Region::parse("us-east-1");
    assert!(region.is_ok());
    let Ok(region) = region else { return };
    let response = serde_json::json!({
        "StackSummaries": [{
            "StackId": STACK_ID,
            "StackStatus": "CREATE_COMPLETE"
        }],
        "NextToken": "page-2"
    });
    let evidence = [
        SnapshotPageEvidence::Succeeded {
            request_token: None,
            response: &response,
            terminal: PageTerminalEvidence::MorePages,
        },
        SnapshotPageEvidence::Failed {
            request_token: Some("page-2"),
        },
    ];
    let result = CloudFormationSnapshotPageSet::from_evidence(region, Some(&evidence));
    assert!(result.is_ok());
    let Ok(page_set) = result else { return };
    assert_eq!(page_set.coverage(), ScopeOutcome::Failed);
    assert_eq!(page_set.failed_page(), Some(1));
    assert_eq!(page_set.evidence_count(), 2);
    assert_eq!(page_set.stacks().count(), 1);
    assert_eq!(
        page_set
            .stacks()
            .next()
            .map(|stack| stack.stack_id().as_str()),
        Some(STACK_ID)
    );
    kani::cover!(page_set.coverage() == ScopeOutcome::Failed && page_set.stacks().count() == 1);
}

#[kani::proof]
#[kani::unwind(128)]
fn terminal_stack_page_yields_complete_coverage_and_parsed_records() {
    const STACK_ID: &str = "arn:aws:cloudformation:us-east-1:000000000000:stack/app/id";
    let region = Region::parse("us-east-1");
    assert!(region.is_ok());
    let Ok(region) = region else { return };
    let response = serde_json::json!({
        "StackSummaries": [{
            "StackId": STACK_ID,
            "StackStatus": "CREATE_COMPLETE"
        }]
    });
    let evidence = [SnapshotPageEvidence::Succeeded {
        request_token: None,
        response: &response,
        terminal: PageTerminalEvidence::Terminal,
    }];
    let result = CloudFormationSnapshotPageSet::from_evidence(region, Some(&evidence));
    assert!(result.is_ok());
    let Ok(page_set) = result else { return };
    assert_eq!(page_set.coverage(), ScopeOutcome::Complete);
    assert_eq!(page_set.terminal_page(), Some(0));
    assert_eq!(page_set.stacks().count(), 1);
    assert_eq!(
        page_set
            .stacks()
            .next()
            .map(|stack| stack.stack_id().as_str()),
        Some(STACK_ID)
    );
    kani::cover!(page_set.coverage() == ScopeOutcome::Complete);
}

#[kani::proof]
#[kani::unwind(128)]
fn terminal_evidence_must_match_the_parsed_next_token() {
    let region = Region::parse("us-east-1");
    assert!(region.is_ok());
    let Ok(region) = region else { return };
    let response = serde_json::json!({"StackSummaries": [], "NextToken": "next"});
    let evidence = [SnapshotPageEvidence::Succeeded {
        request_token: None,
        response: &response,
        terminal: PageTerminalEvidence::Terminal,
    }];
    let result = CloudFormationSnapshotPageSet::from_evidence(region, Some(&evidence));
    assert!(matches!(
        result,
        Err(CloudFormationIngestError::TerminalEvidenceMismatch)
    ));
    kani::cover!(matches!(
        result,
        Err(CloudFormationIngestError::TerminalEvidenceMismatch)
    ));
}

#[kani::proof]
#[kani::unwind(128)]
fn terminal_page_rejects_any_following_page() {
    let region = Region::parse("us-east-1");
    assert!(region.is_ok());
    let Ok(region) = region else { return };
    let terminal = serde_json::json!({"StackSummaries": []});
    let following = serde_json::json!({"StackSummaries": []});
    let evidence = [
        SnapshotPageEvidence::Succeeded {
            request_token: None,
            response: &terminal,
            terminal: PageTerminalEvidence::Terminal,
        },
        SnapshotPageEvidence::Succeeded {
            request_token: None,
            response: &following,
            terminal: PageTerminalEvidence::Terminal,
        },
    ];
    let result = CloudFormationSnapshotPageSet::from_evidence(region, Some(&evidence));
    assert!(matches!(
        result,
        Err(CloudFormationIngestError::PageAfterTerminal)
    ));
    kani::cover!(matches!(
        result,
        Err(CloudFormationIngestError::PageAfterTerminal)
    ));
}

#[kani::proof]
#[kani::unwind(4)]
fn coverage_maps_every_decision_to_the_inventory_outcome() {
    assert_eq!(page_set_coverage(0, false, false), ScopeOutcome::Unobserved);
    assert_eq!(page_set_coverage(0, true, true), ScopeOutcome::Unobserved);
    assert_eq!(page_set_coverage(1, false, false), ScopeOutcome::Partial);
    assert_eq!(page_set_coverage(1, true, false), ScopeOutcome::Complete);
    assert_eq!(page_set_coverage(1, false, true), ScopeOutcome::Failed);
    assert_eq!(page_set_coverage(1, true, true), ScopeOutcome::Failed);
    assert_eq!(page_set_coverage(1024, true, false), ScopeOutcome::Complete);
    kani::cover!(page_set_coverage(0, false, false) == ScopeOutcome::Unobserved);
    kani::cover!(page_set_coverage(1, false, false) == ScopeOutcome::Partial);
    kani::cover!(page_set_coverage(1, true, false) == ScopeOutcome::Complete);
    kani::cover!(page_set_coverage(1, false, true) == ScopeOutcome::Failed);
}

#[kani::proof]
#[kani::unwind(4)]
fn page_limit_accepts_boundary_and_rejects_adjacent_excess() {
    let page_count: u16 = kani::any();
    let accepted = page_count_within_limit(usize::from(page_count));
    assert_eq!(accepted, page_count <= 1024);
    kani::cover!(page_count == 0 && accepted);
    kani::cover!(page_count == 1023 && accepted);
    kani::cover!(page_count == 1024 && accepted);
    kani::cover!(page_count == 1025 && !accepted);
}
