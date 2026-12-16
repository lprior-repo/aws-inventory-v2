use inventory_assessment::iac::cloudformation_stack::{
    CapturedField, StackId, StackParseError, StackStatus, parse_stack,
};
use inventory_core::inventory::Region;
use proptest::prelude::*;
use serde_json::json;

const STACK_ID: &str = "arn:aws:cloudformation:us-east-1:111122223333:stack/app/abc-123";

fn region() -> Region {
    match Region::parse("us-east-1") {
        Ok(region) => region,
        Err(error) => panic!("{error}"),
    }
}

#[test]
fn parse_stack_preserves_identity_region_status_and_evidence() {
    let record = json!({"StackId": STACK_ID, "StackStatus": "CREATE_COMPLETE", "StackName": "app"});
    let parsed = parse_stack(&record, region());
    assert_eq!(
        parsed,
        Ok(
            inventory_assessment::iac::cloudformation_stack::StackRecord {
                stack_id: StackId::parse(STACK_ID).expect("literal stack ID is valid"),
                region: region(),
                status: StackStatus::CreateComplete,
                evidence: inventory_assessment::iac::cloudformation_stack::StackEvidence {
                    stack_id: CapturedField::Present,
                    status: CapturedField::Present,
                },
            }
        )
    );
    assert_eq!(parse_stack(&record, region()), parsed);
}

#[test]
fn parse_stack_rejects_absent_id_after_a_success_without_using_stack_name() {
    let good = json!({"StackId": STACK_ID, "StackStatus": "CREATE_COMPLETE"});
    assert_eq!(
        parse_stack(&good, region()).map(|item| item.stack_id.as_str().to_owned()),
        Ok(STACK_ID.to_owned())
    );
    let missing = json!({"StackName": "app", "StackStatus": "CREATE_COMPLETE"});
    assert_eq!(
        parse_stack(&missing, region()),
        Err(StackParseError::MissingStackId)
    );
}

#[test]
fn parse_stack_rejects_malformed_stack_id_and_non_object_record() {
    let malformed = json!({"StackId": "app", "StackStatus": "CREATE_COMPLETE"});
    assert_eq!(
        parse_stack(&malformed, region()),
        Err(StackParseError::MalformedStackId)
    );
    assert_eq!(
        parse_stack(&json!(null), region()),
        Err(StackParseError::NotObject)
    );
}

#[test]
fn parse_stack_retains_terminal_and_unrecognized_statuses() {
    let terminal = json!({"StackId": STACK_ID, "StackStatus": "DELETE_COMPLETE"});
    let unknown = json!({"StackId": STACK_ID, "StackStatus": "FUTURE_STATUS"});
    assert_eq!(
        parse_stack(&terminal, region()).map(|item| item.status),
        Ok(StackStatus::DeleteComplete)
    );
    assert_eq!(
        parse_stack(&unknown, region()).map(|item| item.status),
        Ok(StackStatus::Unknown("FUTURE_STATUS".to_owned()))
    );
    assert_eq!(
        parse_stack(&terminal, Region::Global),
        Err(StackParseError::MalformedStackId)
    );
}

#[test]
fn parse_stack_rejects_missing_or_non_string_status() {
    let missing = json!({"StackId": STACK_ID});
    let invalid = json!({"StackId": STACK_ID, "StackStatus": 3});
    assert_eq!(
        parse_stack(&missing, region()),
        Err(StackParseError::MissingOrInvalidStatus)
    );
    assert_eq!(
        parse_stack(&invalid, region()),
        Err(StackParseError::MissingOrInvalidStatus)
    );
}

proptest! {
    #[test]
    fn parsed_stack_id_is_exactly_the_captured_id(suffix in "[a-z][a-z0-9-]{0,20}") {
        let id = format!("arn:aws:cloudformation:us-east-1:111122223333:stack/app/{suffix}");
        let parsed = StackId::parse(&id);
        prop_assert_eq!(parsed.map(|stack_id| stack_id.as_str().to_owned()), Ok(id));
    }
}
