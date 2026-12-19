use inventory_assessment::iac::cloudformation_ingest::{
    CloudFormationIngestError, CloudFormationSnapshotPageSet, PageTerminalEvidence,
    SnapshotPageEvidence,
};
use inventory_assessment::iac::cloudformation_stack::{StackParseError, StackStatus};
use inventory_core::inventory::{Region, ScopeOutcome};
use serde_json::{Value, json};

const FIRST_STACK_ID: &str = "arn:aws:cloudformation:us-east-1:111122223333:stack/worker/first";
const SECOND_STACK_ID: &str = "arn:aws:cloudformation:us-east-1:111122223333:stack/worker/second";

fn response(stack_id: &str, status: &str, token: Option<&str>) -> Value {
    let mut value = json!({
        "StackSummaries": [{"StackId": stack_id, "StackStatus": status}]
    });
    if let Some(token) = token {
        if let Some(object) = value.as_object_mut() {
            object.insert("NextToken".to_owned(), Value::String(token.to_owned()));
        }
    }
    value
}

fn succeeded<'a>(
    response: &'a Value,
    request_token: Option<&'a str>,
    terminal: PageTerminalEvidence,
) -> SnapshotPageEvidence<'a> {
    SnapshotPageEvidence::Succeeded {
        request_token,
        response,
        terminal,
    }
}

fn valid_capture(data: &[u8], region: &Region) {
    let status_byte = data.first().copied().unwrap_or_default();
    let status = match status_byte % 3 {
        0 => "CREATE_COMPLETE".to_owned(),
        1 => "UPDATE_COMPLETE".to_owned(),
        _ => format!("FUTURE_STATUS_{status_byte:02x}"),
    };
    let stack_id = format!(
        "arn:aws:cloudformation:us-east-1:111122223333:stack/worker/{:02x}",
        data.get(1).copied().unwrap_or_default()
    );
    let token = format!("next-{:02x}", data.get(2).copied().unwrap_or_default());
    let first = response(&stack_id, &status, Some(&token));
    let second = response(SECOND_STACK_ID, "DELETE_COMPLETE", None);
    let evidence = [
        succeeded(&first, None, PageTerminalEvidence::MorePages),
        succeeded(&second, Some(&token), PageTerminalEvidence::Terminal),
    ];
    let result = CloudFormationSnapshotPageSet::from_evidence(region.clone(), Some(&evidence));
    assert!(result.is_ok());
    if let Ok(snapshot) = result {
        assert_eq!(snapshot.coverage(), ScopeOutcome::Complete);
        assert_eq!(snapshot.terminal_page(), Some(1));
        assert_eq!(
            snapshot.pages().first().and_then(|page| page.next_token()),
            Some(token.as_str())
        );
        let mut stacks = snapshot.stacks();
        assert_eq!(
            stacks.next().map(|stack| stack.stack_id().as_str()),
            Some(stack_id.as_str())
        );
        assert_eq!(
            stacks.next().map(|stack| stack.stack_id().as_str()),
            Some(SECOND_STACK_ID)
        );
        assert_eq!(stacks.next(), None);
        let expected = match status.as_str() {
            "CREATE_COMPLETE" => StackStatus::CreateComplete,
            "UPDATE_COMPLETE" => StackStatus::UpdateComplete,
            _ => StackStatus::Unknown(status),
        };
        assert_eq!(
            snapshot.stacks().next().map(|stack| stack.status()),
            Some(&expected)
        );
    }
}

fn malformed_capture(data: &[u8], region: &Region) {
    let (malformed, expected) = if data.get(1).copied().map_or(0, |byte| byte) & 1 == 0 {
        (
            json!({"StackSummaries": [{"StackStatus": "CREATE_COMPLETE"}]}),
            StackParseError::MissingStackId,
        )
    } else {
        (
            json!({"StackSummaries": [{"StackId": FIRST_STACK_ID, "StackStatus": 17}]}),
            StackParseError::MissingOrInvalidStatus,
        )
    };
    let evidence = [succeeded(&malformed, None, PageTerminalEvidence::Terminal)];
    assert_eq!(
        CloudFormationSnapshotPageSet::from_evidence(region.clone(), Some(&evidence)),
        Err(CloudFormationIngestError::InvalidPage {
            page: 0,
            source: expected,
        }),
    );
}

fn duplicate_capture(data: &[u8], region: &Region) {
    let status_byte = data.get(3).copied().unwrap_or_default();
    let status = match status_byte % 3 {
        0 => "CREATE_COMPLETE".to_owned(),
        1 => "UPDATE_COMPLETE".to_owned(),
        _ => format!("FUTURE_STATUS_{status_byte:02x}"),
    };
    let token = format!("duplicate-{:02x}", data.get(4).copied().unwrap_or_default());
    let first = response(FIRST_STACK_ID, &status, Some(&token));
    let second = response(FIRST_STACK_ID, &status, None);
    let evidence = [
        succeeded(&first, None, PageTerminalEvidence::MorePages),
        succeeded(&second, Some(&token), PageTerminalEvidence::Terminal),
    ];
    let result = CloudFormationSnapshotPageSet::from_evidence(region.clone(), Some(&evidence));
    assert!(result.is_ok());
    if let Ok(snapshot) = result {
        let stacks = snapshot.stacks().collect::<Vec<_>>();
        assert_eq!(snapshot.coverage(), ScopeOutcome::Complete);
        assert_eq!(stacks.len(), 2);
        if let Some(first) = stacks.first() {
            assert!(stacks.get(1).is_some_and(|second| first == second));
        }
    }
}

fn terminal_mismatch(region: &Region) {
    let page = response(FIRST_STACK_ID, "CREATE_COMPLETE", Some("next"));
    let evidence = [succeeded(&page, None, PageTerminalEvidence::Terminal)];
    assert_eq!(
        CloudFormationSnapshotPageSet::from_evidence(region.clone(), Some(&evidence)),
        Err(CloudFormationIngestError::TerminalEvidenceMismatch),
    );
}

fn failure_capture(region: &Region) {
    let first = response(FIRST_STACK_ID, "CREATE_COMPLETE", Some("next"));
    let evidence = [
        succeeded(&first, None, PageTerminalEvidence::MorePages),
        SnapshotPageEvidence::Failed {
            request_token: Some("next"),
        },
    ];
    let result = CloudFormationSnapshotPageSet::from_evidence(region.clone(), Some(&evidence));
    assert!(result.is_ok());
    if let Ok(snapshot) = result {
        assert_eq!(snapshot.coverage(), ScopeOutcome::Failed);
        assert_eq!(snapshot.failed_page(), Some(1));
        assert_eq!(snapshot.stacks().count(), 1);
        assert_eq!(
            snapshot
                .stacks()
                .next()
                .map(|stack| stack.stack_id().as_str()),
            Some(FIRST_STACK_ID)
        );
    }
}

fn rejected_then_recovered_capture(region: &Region) {
    let first = response(FIRST_STACK_ID, "CREATE_COMPLETE", Some("next"));
    let second = response(FIRST_STACK_ID, "UPDATE_COMPLETE", None);
    let rejected = [
        succeeded(&first, None, PageTerminalEvidence::MorePages),
        succeeded(&second, Some("wrong"), PageTerminalEvidence::Terminal),
    ];
    assert_eq!(
        CloudFormationSnapshotPageSet::from_evidence(region.clone(), Some(&rejected)),
        Err(CloudFormationIngestError::RequestTokenMismatch),
    );

    let recovery = [
        succeeded(&first, None, PageTerminalEvidence::MorePages),
        succeeded(&second, Some("next"), PageTerminalEvidence::Terminal),
    ];
    let result = CloudFormationSnapshotPageSet::from_evidence(region.clone(), Some(&recovery));
    assert!(result.is_ok());
    if let Ok(snapshot) = result {
        let stacks = snapshot.stacks().collect::<Vec<_>>();
        assert_eq!(snapshot.coverage(), ScopeOutcome::Complete);
        assert_eq!(stacks.len(), 2);
        assert_eq!(
            stacks.first().map(|stack| stack.stack_id().as_str()),
            Some(FIRST_STACK_ID)
        );
        assert_eq!(
            stacks.get(1).map(|stack| stack.stack_id().as_str()),
            Some(FIRST_STACK_ID)
        );
        assert_eq!(
            stacks.first().map(|stack| stack.status()),
            Some(&StackStatus::CreateComplete)
        );
        assert_eq!(
            stacks.get(1).map(|stack| stack.status()),
            Some(&StackStatus::UpdateComplete)
        );
    }
}

pub(super) fn exercise(data: &[u8], region: &Region) {
    valid_capture(data, region);
    malformed_capture(data, region);
    duplicate_capture(data, region);
    terminal_mismatch(region);
    failure_capture(region);
    rejected_then_recovered_capture(region);
}
