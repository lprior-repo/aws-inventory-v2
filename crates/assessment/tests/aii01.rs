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

use inventory_assessment::iac::cloudformation_stack::{
    CapturedField, StackId, StackListPage, StackParseError, StackRecord, StackStatus, parse_stack,
    parse_stack_list_response,
};
use inventory_core::inventory::{InventoryError, Region};
use proptest::prelude::*;
use serde_json::{Value, json};
use std::fmt::Debug;

#[path = "aii14.rs"]
mod aii14;
#[path = "aii01/regions.rs"]
mod regions;

const STACK_ID: &str = "arn:aws:cloudformation:us-east-1:111122223333:stack/app/abc-123";
const CAPTURED_FIELDS: [CapturedField; 2] = [CapturedField::Present; 2];

fn region() -> Result<Region, InventoryError> {
    Region::parse("us-east-1")
}

fn check_equal<T: Debug + PartialEq>(left: T, right: T) -> Result<(), String> {
    if left == right {
        Ok(())
    } else {
        Err(format!("{left:?} != {right:?}"))
    }
}

fn stack_record(stack_id: &str, status: &str) -> Value {
    json!({"StackId": stack_id, "StackStatus": status})
}

fn stack_arn(name: &str, uuid: &str) -> String {
    format!("arn:aws:cloudformation:us-east-1:111122223333:stack/{name}/{uuid}")
}

fn captured_page(summaries: Vec<Value>, next_token: Option<Value>) -> Value {
    Value::Object(
        [("StackSummaries".to_owned(), Value::Array(summaries))]
            .into_iter()
            .chain(next_token.map(|token| ("NextToken".to_owned(), token)))
            .collect(),
    )
}

fn captured_summaries_mut(response: &mut Value) -> Option<&mut Vec<Value>> {
    response.get_mut("StackSummaries")?.as_array_mut()
}

fn stack_observation(record: &StackRecord) -> (&str, &str, &StackStatus, [CapturedField; 2]) {
    (
        record.stack_id().as_str(),
        record.region().as_str(),
        record.status(),
        [record.evidence().stack_id(), record.evidence().status()],
    )
}

fn check_single_stack_page(
    page: &StackListPage,
    id: &str,
    region_name: &str,
    status: &StackStatus,
    next_token: Option<&str>,
) -> Result<(), String> {
    let [record] = page.records() else {
        return Err(format!("expected one stack, got {:?}", page.records()));
    };
    check_equal(
        stack_observation(record),
        (id, region_name, status, CAPTURED_FIELDS),
    )?;
    check_equal(page.next_token(), next_token)
}

#[test]
fn parse_stack_preserves_identity_region_status_and_evidence() -> Result<(), String> {
    let record = stack_record(STACK_ID, "CREATE_COMPLETE");
    let region = region().map_err(|error| error.to_string())?;
    let parsed = parse_stack(&record, region.clone());
    check_equal(
        parsed.as_ref().map(|item| item.stack_id().as_str()),
        Ok(STACK_ID),
    )?;
    check_equal(
        parsed.as_ref().map(|item| item.region().as_str()),
        Ok("us-east-1"),
    )?;
    check_equal(
        parsed.as_ref().map(|item| item.status()),
        Ok(&StackStatus::CreateComplete),
    )?;
    check_equal(
        parsed.as_ref().map(|item| item.evidence().stack_id()),
        Ok(CapturedField::Present),
    )?;
    check_equal(
        parsed.as_ref().map(|item| item.evidence().status()),
        Ok(CapturedField::Present),
    )?;
    check_equal(parse_stack(&record, region), parsed)?;
    Ok(())
}

#[test]
fn parse_stack_rejects_absent_id_after_a_success_without_using_stack_name() -> Result<(), String> {
    let region = region().map_err(|error| error.to_string())?;
    let good = stack_record(STACK_ID, "CREATE_COMPLETE");
    check_equal(
        parse_stack(&good, region.clone()).map(|item| item.stack_id().as_str().to_owned()),
        Ok(STACK_ID.to_owned()),
    )?;
    let missing = json!({"StackName": "app", "StackStatus": "CREATE_COMPLETE"});
    check_equal(
        parse_stack(&missing, region),
        Err(StackParseError::MissingStackId),
    )?;
    Ok(())
}

#[test]
fn parse_stack_rejects_malformed_stack_id_and_non_object_record() -> Result<(), String> {
    let region = region().map_err(|error| error.to_string())?;
    let malformed = stack_record("app", "CREATE_COMPLETE");
    check_equal(
        parse_stack(&malformed, region.clone()),
        Err(StackParseError::MalformedStackId),
    )?;
    let non_string_id = json!({
        "StackId": 7,
        "StackName": "app",
        "StackStatus": "CREATE_COMPLETE"
    });
    check_equal(
        parse_stack(&non_string_id, region.clone()),
        Err(StackParseError::MalformedStackId),
    )?;
    check_equal(
        parse_stack(&json!(null), region),
        Err(StackParseError::NotObject),
    )?;
    Ok(())
}

#[test]
fn parse_stack_retains_terminal_and_unrecognized_statuses() -> Result<(), String> {
    let region = region().map_err(|error| error.to_string())?;
    let terminal = stack_record(STACK_ID, "DELETE_COMPLETE");
    let unknown = stack_record(STACK_ID, "FUTURE_STATUS");
    check_equal(
        parse_stack(&terminal, region.clone()).map(|item| item.status().clone()),
        Ok(StackStatus::DeleteComplete),
    )?;
    for (raw_status, expected) in [
        ("DELETE_IN_PROGRESS", StackStatus::DeleteInProgress),
        ("DELETE_FAILED", StackStatus::DeleteFailed),
    ] {
        check_equal(
            parse_stack(&stack_record(STACK_ID, raw_status), region.clone())
                .map(|item| item.status().clone()),
            Ok(expected),
        )?;
    }
    check_equal(
        parse_stack(&unknown, region).map(|item| item.status().clone()),
        Ok(StackStatus::Unknown("FUTURE_STATUS".to_owned())),
    )?;
    check_equal(
        parse_stack(&terminal, Region::Global),
        Err(StackParseError::MalformedStackId),
    )?;
    Ok(())
}

#[test]
fn parse_stack_rejects_missing_or_non_string_status() -> Result<(), String> {
    let region = region().map_err(|error| error.to_string())?;
    let missing = json!({"StackId": STACK_ID});
    let invalid = json!({"StackId": STACK_ID, "StackStatus": 3});
    let empty = stack_record(STACK_ID, "");
    check_equal(
        parse_stack(&missing, region.clone()),
        Err(StackParseError::MissingOrInvalidStatus),
    )?;
    check_equal(
        parse_stack(&invalid, region.clone()),
        Err(StackParseError::MissingOrInvalidStatus),
    )?;
    check_equal(
        parse_stack(&empty, region),
        Err(StackParseError::MissingOrInvalidStatus),
    )?;
    Ok(())
}

#[test]
fn parse_stack_rejects_malformed_arn_partition_account_service_and_resource() -> Result<(), String>
{
    let region = region().map_err(|error| error.to_string())?;
    for stack_id in [
        "arn:azure:cloudformation:us-east-1:111122223333:stack/app/id",
        "arn:aws-:cloudformation:us-east-1:111122223333:stack/app/id",
        "arn:aws-!:cloudformation:us-east-1:111122223333:stack/app/id",
        "arn:aws-cn:cloudformation:us-east-1:111122223333:stack/app/id",
        "arn:aws:cloudformation:us-east-1:111122223333:stack/app/bad id",
        "arn:aws:cloudformation:us-east-1:abcdefgh1234:stack/app/id",
        "arn:aws:cloudformation:us-east-1:abc456789012:stack/app/id",
        "arn:aws:cloudformation:us-east-foo:111122223333:stack/app/id",
        "arn:aws:cloudformation:us-west-2:111122223333:stack/app/id",
        "arn:aws:other-service:us-east-1:111122223333:stack/app/id",
        "arn:aws:cloudformation::111122223333:stack/app/id",
        "arn:aws:cloudformation:us-east-1:111122223333:resource/app/id",
        "arn:aws:cloudformation:us-east-1:111122223333:stack/app/",
        "arn:aws:cloudformation:us-east-1:111122223333:stack/app/id/extra",
    ] {
        check_equal(
            parse_stack(&stack_record(stack_id, "CREATE_COMPLETE"), region.clone()),
            Err(StackParseError::MalformedStackId),
        )?;
    }
    Ok(())
}

#[test]
fn stack_id_rejects_nonnumeric_region_suffix() -> Result<(), String> {
    check_equal(
        StackId::parse("arn:aws:cloudformation:us-east-foo:111122223333:stack/app/abc"),
        Err(StackParseError::MalformedStackId),
    )
}

#[test]
fn parse_captured_stack_list_preserves_order_and_publishes_no_partial_result() -> Result<(), String>
{
    let region = region().map_err(|error| error.to_string())?;
    let first_id = stack_arn("worker", "first-id");
    let second_id = stack_arn("app", "second-id");
    let captured = captured_page(
        vec![
            stack_record(&first_id, "CREATE_COMPLETE"),
            stack_record(&second_id, "DELETE_COMPLETE"),
        ],
        Some(json!("next-page")),
    );
    let page =
        parse_stack_list_response(&captured, region.clone()).map_err(|error| error.to_string())?;
    let [first, second] = page.records() else {
        return Err(format!(
            "expected two captured stacks, got {:?}",
            page.records()
        ));
    };
    for (record, id, status) in [
        (first, first_id.as_str(), StackStatus::CreateComplete),
        (second, second_id.as_str(), StackStatus::DeleteComplete),
    ] {
        check_equal(
            stack_observation(record),
            (id, "us-east-1", &status, CAPTURED_FIELDS),
        )?;
    }
    check_equal(page.next_token(), Some("next-page"))?;

    let missing_id = json!({
        "StackSummaries": [
            {"StackId": first_id, "StackStatus": "CREATE_COMPLETE"},
            {"StackName": "app", "StackStatus": "CREATE_COMPLETE"}
        ],
        "NextToken": "rejected-missing"
    });
    check_equal(
        parse_stack_list_response(&missing_id, region.clone()),
        Err(StackParseError::MissingStackId),
    )?;
    let malformed_id = json!({
        "StackSummaries": [
            {"StackId": first_id, "StackStatus": "CREATE_COMPLETE"},
            {
                "StackId": "arn:aws:cloudformation:us-east-1:111122223333:stack/app/*",
                "StackName": "app",
                "StackStatus": "CREATE_COMPLETE"
            }
        ],
        "NextToken": "rejected-malformed"
    });
    check_equal(
        parse_stack_list_response(&captured, region.clone()).as_ref(),
        Ok(&page),
    )?;
    check_equal(
        parse_stack_list_response(&malformed_id, region.clone()),
        Err(StackParseError::MalformedStackId),
    )?;
    for invalid in [
        "arn:aws:cloudformation:us-east-1:11112222333:stack/app/id",
        "arn:aws:cloudformation:us-east-1:1111222233334:stack/app/id",
        "arn:aws-cn:cloudformation:us-east-1:111122223333:stack/app/id",
    ] {
        let response = json!({
            "StackSummaries": [
                {"StackId": first_id, "StackStatus": "CREATE_COMPLETE"},
                {"StackId": invalid, "StackStatus": "CREATE_COMPLETE"}
            ]
        });
        check_equal(
            parse_stack_list_response(&response, region.clone()),
            Err(StackParseError::MalformedStackId),
        )?;
    }
    check_equal(
        parse_stack_list_response(&captured, region.clone()).as_ref(),
        Ok(&page),
    )?;
    for (suffix, raw, status, token) in [
        (
            "terminal-id",
            "DELETE_COMPLETE",
            StackStatus::DeleteComplete,
            Some(Value::Null),
        ),
        (
            "recovered-id",
            "CREATE_COMPLETE",
            StackStatus::CreateComplete,
            None,
        ),
    ] {
        let id = stack_arn("app", suffix);
        let recovery = captured_page(vec![stack_record(&id, raw)], token);
        let recovered = parse_stack_list_response(&recovery, region.clone())
            .map_err(|error| error.to_string())?;
        let [record] = recovered.records() else {
            return Err(format!(
                "expected one recovered stack, got {:?}",
                recovered.records()
            ));
        };
        check_equal(
            stack_observation(record),
            (id.as_str(), "us-east-1", &status, CAPTURED_FIELDS),
        )?;
        check_equal(recovered.next_token(), None)?;
    }
    check_equal(parse_stack_list_response(&captured, region), Ok(page))?;
    Ok(())
}

#[test]
fn parse_stack_list_prioritizes_invalid_id_over_missing_status_and_recovers() -> Result<(), String>
{
    let region = region().map_err(|error| error.to_string())?;
    let initial = captured_page(
        vec![stack_record(STACK_ID, "CREATE_COMPLETE")],
        Some(json!("initial-page")),
    );
    let initial_page =
        parse_stack_list_response(&initial, region.clone()).map_err(|error| error.to_string())?;
    check_single_stack_page(
        &initial_page,
        STACK_ID,
        "us-east-1",
        &StackStatus::CreateComplete,
        Some("initial-page"),
    )?;

    let recovered_id = stack_arn("recovered", "after-invalid-id");
    let recovery = captured_page(vec![stack_record(&recovered_id, "DELETE_COMPLETE")], None);
    for (kind, invalid_summary) in [
        ("malformed string", json!({"StackId": "app"})),
        ("non-string", json!({"StackId": 7})),
        (
            "wrong region",
            json!({
                "StackId": "arn:aws:cloudformation:eu-west-1:111122223333:stack/app/x",
                "StackStatus": 7
            }),
        ),
    ] {
        let rejected = captured_page(
            vec![stack_record(STACK_ID, "CREATE_COMPLETE"), invalid_summary],
            Some(json!("rejected-page")),
        );
        check_equal(
            parse_stack_list_response(&rejected, region.clone()),
            Err(StackParseError::MalformedStackId),
        )
        .map_err(|error| format!("{kind} ID with missing status: {error}"))?;
        let recovered = parse_stack_list_response(&recovery, region.clone())
            .map_err(|error| error.to_string())?;
        check_single_stack_page(
            &recovered,
            &recovered_id,
            "us-east-1",
            &StackStatus::DeleteComplete,
            None,
        )?;
    }
    Ok(())
}

fn check_next_token_boundary(unit: char, bytes: usize) -> Result<(), String> {
    let scope = region().map_err(|error| error.to_string())?;
    let mut token = String::with_capacity(bytes + 1);
    token.extend(std::iter::repeat_n(unit, 1024));
    let mut response = captured_page(Vec::new(), Some(Value::String(token)));
    let page =
        parse_stack_list_response(&response, scope.clone()).map_err(|error| error.to_string())?;
    let Some(Value::String(string_token)) = response.get_mut("NextToken") else {
        return Err("expected a string in the NextToken fixture".to_owned());
    };
    check_equal(string_token.len(), bytes)?;
    check_equal(page.records().len(), 0)?;
    check_equal(page.next_token(), Some(string_token.as_str()))?;

    string_token.push('t');
    check_equal(string_token.len(), bytes + 1)?;
    check_equal(
        parse_stack_list_response(&response, scope.clone()),
        Err(StackParseError::InvalidNextToken),
    )?;
    let Some(Value::String(token_value)) = response.get_mut("NextToken") else {
        return Err("missing rejected token".to_owned());
    };
    check_equal(token_value.pop(), Some('t'))?;
    check_equal(parse_stack_list_response(&response, scope), Ok(page))
}

#[test]
fn parse_stack_list_enforces_service_token_character_limit() -> Result<(), String> {
    check_next_token_boundary('t', 1024)?;
    check_next_token_boundary('é', 2048)?;
    check_next_token_boundary('\u{10000}', 4096)
}

#[test]
fn compact_page_can_hold_more_than_a_thousand_distinct_stacks() -> Result<(), String> {
    let scope = region().map_err(|error| error.to_string())?;
    let summaries = (0..1001)
        .map(|n| stack_record(&stack_arn("app", &n.to_string()), "DELETE_COMPLETE"))
        .collect();
    let response = captured_page(summaries, Some(json!("continue")));
    let page = parse_stack_list_response(&response, scope).map_err(|error| error.to_string())?;
    check_equal(page.records().len(), 1001)?;
    check_equal(page.next_token(), Some("continue"))?;
    for (n, record) in page.records().iter().enumerate() {
        check_equal(
            record.stack_id().as_str(),
            stack_arn("app", &n.to_string()).as_str(),
        )?;
        check_equal(record.status(), &StackStatus::DeleteComplete)?;
    }
    Ok(())
}

#[test]
fn parse_stack_list_response_rejects_invalid_summaries_and_tokens() -> Result<(), String> {
    let scope = region().map_err(|error| error.to_string())?;
    for response in [json!({}), json!({"StackSummaries": {}})] {
        check_equal(
            parse_stack_list_response(&response, scope.clone()),
            Err(StackParseError::MissingOrInvalidStackSummaries),
        )?;
    }
    for token in [json!(7), json!("")] {
        let response = captured_page(Vec::new(), Some(token));
        check_equal(
            parse_stack_list_response(&response, scope.clone()),
            Err(StackParseError::InvalidNextToken),
        )?;
    }
    Ok(())
}

#[test]
fn parse_stack_list_response_preserves_import_and_update_rollback_statuses() -> Result<(), String> {
    let cases = [
        ("IMPORT_IN_PROGRESS", StackStatus::ImportInProgress),
        ("IMPORT_COMPLETE", StackStatus::ImportComplete),
        (
            "IMPORT_ROLLBACK_IN_PROGRESS",
            StackStatus::ImportRollbackInProgress,
        ),
        ("IMPORT_ROLLBACK_FAILED", StackStatus::ImportRollbackFailed),
        (
            "IMPORT_ROLLBACK_COMPLETE",
            StackStatus::ImportRollbackComplete,
        ),
        (
            "UPDATE_ROLLBACK_IN_PROGRESS",
            StackStatus::UpdateRollbackInProgress,
        ),
        ("UPDATE_ROLLBACK_FAILED", StackStatus::UpdateRollbackFailed),
        (
            "UPDATE_ROLLBACK_COMPLETE_CLEANUP_IN_PROGRESS",
            StackStatus::UpdateRollbackCompleteCleanupInProgress,
        ),
        (
            "UPDATE_ROLLBACK_COMPLETE",
            StackStatus::UpdateRollbackComplete,
        ),
    ];
    let response = json!({
        "StackSummaries": cases
            .iter()
            .map(|(raw_status, _)| stack_record(STACK_ID, raw_status))
            .collect::<Vec<_>>()
    });
    let page = parse_stack_list_response(&response, region().map_err(|error| error.to_string())?)
        .map_err(|error| error.to_string())?;
    check_equal(page.records().len(), cases.len())?;
    for (record, (_, expected_status)) in page.records().iter().zip(cases.iter()) {
        check_equal(record.status(), expected_status)?;
    }
    Ok(())
}

#[test]
fn parse_stack_accepts_valid_aws_arn_and_rejects_invalid_stack_name_shapes() -> Result<(), String> {
    let region = region().map_err(|error| error.to_string())?;
    let accepted = stack_arn("App-Stack9", "id");
    check_equal(
        parse_stack(&stack_record(&accepted, "CREATE_COMPLETE"), region.clone())
            .map(|record| record.stack_id().as_str().to_owned()),
        Ok(accepted),
    )?;
    for name in ["1stack", "bad.name", "bad name", "bad\\tname"] {
        let invalid = stack_arn(name, "id");
        check_equal(
            parse_stack(&stack_record(&invalid, "CREATE_COMPLETE"), region.clone()),
            Err(StackParseError::MalformedStackId),
        )?;
    }
    for id in [
        "arn:aws:cloudformation:us-east-1:111122223333:stack/app/*",
        "arn:aws:cloudformation:us-east-1:111122223333:stack/app/?",
        "arn:aws:cloudformation:us-east-1:111122223333:stack/app/id.part",
        "arn:aws:cloudformation:us-east-1:111122223333:stack/app/id:part",
    ] {
        check_equal(
            parse_stack(&stack_record(id, "CREATE_COMPLETE"), region.clone()),
            Err(StackParseError::MalformedStackId),
        )?;
    }
    Ok(())
}

#[test]
fn parse_stack_enforces_status_length_boundary() -> Result<(), String> {
    let region = region().map_err(|error| error.to_string())?;
    let maximum_status = "x".repeat(1024);
    let maximum = stack_record(STACK_ID, &maximum_status);
    check_equal(
        parse_stack(&maximum, region.clone()).map(|record| record.status().clone()),
        Ok(StackStatus::Unknown(maximum_status)),
    )?;
    let oversized_status = format!("{}x", "x".repeat(1024));
    check_equal(
        parse_stack(&stack_record(STACK_ID, &oversized_status), region),
        Err(StackParseError::MissingOrInvalidStatus),
    )?;
    Ok(())
}

#[test]
fn parse_stack_enforces_stack_name_length_boundary() -> Result<(), String> {
    let region = region().map_err(|error| error.to_string())?;
    let mut maximum_name = String::from("A");
    while maximum_name.len() < 128 {
        maximum_name.push('a');
    }
    let maximum_id = stack_arn(&maximum_name, "id");
    check_equal(
        parse_stack(
            &stack_record(&maximum_id, "CREATE_COMPLETE"),
            region.clone(),
        )
        .map(|record| record.stack_id().as_str().to_owned()),
        Ok(maximum_id),
    )?;
    maximum_name.push('a');
    let overlong_id = stack_arn(&maximum_name, "id");
    check_equal(
        parse_stack(&stack_record(&overlong_id, "CREATE_COMPLETE"), region),
        Err(StackParseError::MalformedStackId),
    )?;
    Ok(())
}

#[test]
fn parse_stack_enforces_arn_length_boundary() -> Result<(), String> {
    let region = region().map_err(|error| error.to_string())?;
    let mut maximum_id = String::from("arn:aws:cloudformation:us-east-1:111122223333:stack/app/");
    while maximum_id.len() < 1024 {
        maximum_id.push('x');
    }
    check_equal(maximum_id.len(), 1024)?;
    check_equal(
        parse_stack(
            &stack_record(&maximum_id, "CREATE_COMPLETE"),
            region.clone(),
        )
        .map(|record| record.stack_id().as_str().len()),
        Ok(1024),
    )?;
    maximum_id.push('x');
    check_equal(
        parse_stack(&stack_record(&maximum_id, "CREATE_COMPLETE"), region),
        Err(StackParseError::MalformedStackId),
    )?;
    Ok(())
}

proptest! {
    #[test]
    fn parsed_stack_id_is_exactly_the_captured_id(suffix in "[a-z][a-z0-9-]{0,20}") {
        let id = stack_arn("app", &suffix);
        let parsed = StackId::parse(&id);
        prop_assert_eq!(parsed.as_ref().map(StackId::as_str), Ok(id.as_str()));
    }
}

#[derive(Clone, Copy, Debug)]
enum BadSummary {
    MissingId,
    MalformedId,
    InvalidStatus,
    NotObject,
}

impl BadSummary {
    fn fixture(self) -> (Value, StackParseError) {
        match self {
            Self::MissingId => (
                json!({"StackName": "app", "StackStatus": "DELETE_COMPLETE"}),
                StackParseError::MissingStackId,
            ),
            Self::MalformedId => (
                json!({"StackName": "app", "StackId": "app", "StackStatus": "DELETE_COMPLETE"}),
                StackParseError::MalformedStackId,
            ),
            Self::InvalidStatus => (
                json!({"StackId": STACK_ID, "StackStatus": 7}),
                StackParseError::MissingOrInvalidStatus,
            ),
            Self::NotObject => (Value::Null, StackParseError::NotObject),
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        rng_seed: proptest::test_runner::RngSeed::Fixed(1101),
        ..ProptestConfig::default()
    })]

    #[test]
    fn mixed_stack_pages_preserve_order_reject_atomically_and_recover_without_token(
        before in prop::collection::vec((any::<u16>(), any::<bool>()), 1..5),
        after in prop::collection::vec((any::<u16>(), any::<bool>()), 1..5),
        token in "page-[a-z0-9]{1,12}",
        null_token in any::<bool>(),
        fault in prop_oneof![
            Just(BadSummary::MissingId), Just(BadSummary::MalformedId),
            Just(BadSummary::InvalidStatus), Just(BadSummary::NotObject),
        ],
    ) {
        let region = region().map_err(|error| TestCaseError::fail(error.to_string()))?;
        let bad_position = before.len();
        let expected: Vec<_> = before
            .into_iter()
            .chain([(0, true)])
            .chain(after)
            .enumerate()
            .map(|(position, (nonce, terminal))| {
                let (raw, status) = if terminal {
                    ("DELETE_COMPLETE", StackStatus::DeleteComplete)
                } else {
                    ("UPDATE_IN_PROGRESS", StackStatus::UpdateInProgress)
                };
                (stack_arn("app", &format!("{nonce}-{position}")), raw, status)
            })
            .collect();
        let summaries = expected.iter().map(|(id, raw, _)| stack_record(id, raw)).collect();
        let mut response = captured_page(summaries, Some(json!(token)));
        let page = parse_stack_list_response(&response, region.clone())
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(page.next_token(), Some(token.as_str()));
        prop_assert_eq!(page.records().len(), expected.len());
        for (record, (id, _, status)) in page.records().iter().zip(&expected) {
            prop_assert_eq!(
                stack_observation(record),
                (id.as_str(), "us-east-1", status, CAPTURED_FIELDS),
            );
        }

        let (invalid_row, error) = fault.fixture();
        let row = captured_summaries_mut(&mut response)
            .and_then(|item_summaries| item_summaries.get_mut(bad_position))
            .ok_or_else(|| TestCaseError::fail("missing mixed-page fixture row"))?;
        *row = invalid_row;
        let rejected_token = response
            .get_mut("NextToken")
            .ok_or_else(|| TestCaseError::fail("missing mixed-page fixture token"))?;
        *rejected_token = json!("rejected-page");
        prop_assert_eq!(
            parse_stack_list_response(&response, region.clone()),
            Err(error),
        );

        let recovery = captured_page(
            vec![stack_record(STACK_ID, "UPDATE_COMPLETE")],
            null_token.then_some(Value::Null),
        );
        let recovered = parse_stack_list_response(&recovery, region)
            .map_err(|item_error| TestCaseError::fail(item_error.to_string()))?;
        let [record] = recovered.records() else {
            return Err(TestCaseError::fail("expected one recovered stack"));
        };
        prop_assert_eq!(
            stack_observation(record),
            (STACK_ID, "us-east-1", &StackStatus::UpdateComplete, CAPTURED_FIELDS),
        );
        prop_assert_eq!(recovered.next_token(), None);
    }
}
