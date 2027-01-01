use super::{CapturedField, StackId, StackParseError, StackStatus, parse_stack_list_response};
use inventory_core::inventory::{InventoryError, Region};
use proptest::prelude::*;
use serde_json::{Value, json};

const VALID_ID: &str = "arn:aws:cloudformation:us-east-1:111122223333:stack/app/id";

#[test]
fn page_rejects_invalid_partition_grammar_even_when_the_region_matches()
-> Result<(), InventoryError> {
    for (partition, region) in [
        ("aws", "zz-east-1"),
        ("aws", "zz-north-1"),
        ("aws", "us-unknown-1"),
        ("aws", "us-east-coast-1"),
        ("aws", "us-gov-west-1"),
        ("aws-us-gov", "us-gov-west-coast-1"),
        ("aws-cn", "cn-north-coast-1"),
        ("aws-eusc", "eusc-east-1"),
        ("aws-eusc", "eusc-deu-east-1"),
    ] {
        let id = format!("arn:{partition}:cloudformation:{region}:111122223333:stack/app/id");
        let response =
            json!({"StackSummaries": [{"StackId": id, "StackStatus": "DELETE_COMPLETE"}]});
        assert_eq!(StackId::parse(&id), Err(StackParseError::MalformedStackId));
        assert_eq!(
            parse_stack_list_response(&response, Region::parse(region)?),
            Err(StackParseError::MalformedStackId),
        );
    }
    Ok(())
}

#[test]
fn page_caps_combined_id_and_status_bytes() -> Result<(), InventoryError> {
    let region = Region::parse("us-east-1")?;
    let status = format!("雲{}", "x".repeat(1024 - VALID_ID.len() - "雲".len()));
    let row = json!({"StackId": VALID_ID, "StackStatus": status});
    let mut response = json!({"StackSummaries": vec![row; 1024]});
    let result = parse_stack_list_response(&response, region.clone());
    assert_eq!(result.as_ref().map(|page| page.records().len()), Ok(1024));
    response["StackSummaries"][1023]["StackStatus"] = Value::String(format!("{status}x"));
    assert_eq!(
        parse_stack_list_response(&response, region.clone()),
        Err(StackParseError::TooManyStackSummaries),
    );
    response["StackSummaries"][1023]["StackStatus"] = Value::String(status);
    assert_eq!(parse_stack_list_response(&response, region), result);
    Ok(())
}

#[test]
fn regional_grammar_has_no_extra_partition_or_region() {
    let report = include_str!("../../../../../catalog/aws-service-regions.report");
    let mut expected: Vec<_> = report
        .lines()
        .filter_map(|line| line.strip_prefix("cloudformation\tcloudformation\t"))
        .map(|region| {
            let partition = if region.starts_with("cn-") {
                "aws-cn"
            } else if region.starts_with("us-gov-") {
                "aws-us-gov"
            } else if region.starts_with("eusc-") {
                "aws-eusc"
            } else {
                "aws"
            };
            (partition, region)
        })
        .collect();
    expected.extend([
        ("aws-iso", "us-iso-east-1"),
        ("aws-iso", "us-iso-west-1"),
        ("aws-iso-b", "us-isob-east-1"),
        ("aws-iso-b", "us-isob-west-1"),
        ("aws-iso-e", "eu-isoe-west-1"),
        ("aws-iso-f", "us-isof-east-1"),
        ("aws-iso-f", "us-isof-south-1"),
    ]);
    let mut actual = super::arn::REGIONS.to_vec();
    actual.sort_unstable();
    expected.sort_unstable();
    assert_eq!(actual, expected);
}

#[test]
fn page_status_limit_counts_bytes_and_preserves_the_original_value() -> Result<(), InventoryError> {
    let region = Region::parse("us-east-1")?;
    let at_limit = "é".repeat(512);
    let above_limit = format!("{at_limit}a");
    let response = json!({"StackSummaries": [{"StackId": VALID_ID, "StackStatus": at_limit}]});
    let accepted = parse_stack_list_response(&response, region.clone());
    assert_eq!(
        accepted
            .as_ref()
            .ok()
            .and_then(|page| page.records().first())
            .map(|record| record.status()),
        Some(&StackStatus::Unknown(at_limit)),
    );
    let oversized = json!({"StackSummaries": [{"StackId": VALID_ID, "StackStatus": above_limit}]});
    assert_eq!(
        parse_stack_list_response(&oversized, region),
        Err(StackParseError::MissingOrInvalidStatus),
    );
    Ok(())
}

fn mixed_page(rows: &[(u16, bool)]) -> (Value, Vec<(String, StackStatus)>) {
    let (summaries, expected): (Vec<_>, Vec<_>) = rows
        .iter()
        .enumerate()
        .map(|(index, (suffix, terminal))| {
            let id =
                format!("arn:aws:cloudformation:us-east-1:111122223333:stack/app/{index}-{suffix}");
            let (wire, status) = if *terminal {
                ("DELETE_COMPLETE", StackStatus::DeleteComplete)
            } else {
                (
                    "FUTURE_STATUS",
                    StackStatus::Unknown("FUTURE_STATUS".to_owned()),
                )
            };
            (json!({"StackId": id, "StackStatus": wire}), (id, status))
        })
        .unzip();
    (Value::Array(summaries), expected)
}

proptest! {
    #[test]
    fn mixed_page_preserves_order_and_recovers_without_a_stale_token(
        rows in prop::collection::vec((any::<u16>(), any::<bool>()), 1..=5),
        absent_id in any::<bool>(),
        token in "[a-z]{1,16}",
    ) {
        let region = Region::parse("us-east-1")
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let (summaries, expected) = mixed_page(&rows);
        let Value::Array(mut array_rows) = summaries else {
            return Err(TestCaseError::fail("fixture did not produce stack summaries"));
        };
        let accepted = parse_stack_list_response(
            &json!({"StackSummaries": array_rows, "NextToken": token}),
            region.clone(),
        ).map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(accepted.next_token(), Some(token.as_str()));
        prop_assert_eq!(accepted.records().len(), expected.len());
        for (record, (id, status)) in accepted.records().iter().zip(&expected) {
            prop_assert_eq!(record.stack_id().as_str(), id.as_str());
            prop_assert_eq!(record.status(), status);
            prop_assert_eq!(record.region(), &region);
            prop_assert_eq!(record.evidence().stack_id(), CapturedField::Present);
            prop_assert_eq!(record.evidence().status(), CapturedField::Present);
        }
        let (bad, error) = if absent_id {
            (json!({"StackName": "app", "StackStatus": "DELETE_COMPLETE"}), StackParseError::MissingStackId)
        } else {
            (json!({"StackId": "arn:aws:cloudformation:us-east-1:111122223333:stack/app/*", "StackName": "app", "StackStatus": "DELETE_COMPLETE"}), StackParseError::MalformedStackId)
        };
        array_rows.push(bad);
        let rejected = parse_stack_list_response(
            &json!({"StackSummaries": array_rows, "NextToken": "rejected"}),
            region.clone(),
        );
        prop_assert_eq!(rejected, Err(error));
        prop_assert!(array_rows.pop().is_some());
        let recovered = parse_stack_list_response(&json!({"StackSummaries": array_rows}), region)
            .map_err(|item_error| TestCaseError::fail(item_error.to_string()))?;
        prop_assert_eq!(recovered.next_token(), None);
        prop_assert_eq!(recovered.records(), accepted.records());
    }
}
