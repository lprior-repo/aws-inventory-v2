use super::{
    CAPTURED_FIELDS, STACK_ID, captured_page, check_equal, check_single_stack_page, stack_arn,
    stack_observation, stack_record,
};
use inventory_assessment::iac::cloudformation_stack::{
    StackId, StackParseError, StackStatus, parse_stack, parse_stack_list_response,
};
use inventory_core::inventory::Region;
use serde_json::Value;

const REGION_REPORT: &str = include_str!("../../../../catalog/aws-service-regions.report");
const ISOLATED_REGIONS: [(&str, &str); 7] = [
    ("aws-iso", "us-iso-east-1"),
    ("aws-iso", "us-iso-west-1"),
    ("aws-iso-b", "us-isob-east-1"),
    ("aws-iso-b", "us-isob-west-1"),
    ("aws-iso-e", "eu-isoe-west-1"),
    ("aws-iso-f", "us-isof-east-1"),
    ("aws-iso-f", "us-isof-south-1"),
];
const PARTITIONS: [&str; 8] = [
    "aws",
    "aws-cn",
    "aws-us-gov",
    "aws-eusc",
    "aws-iso",
    "aws-iso-b",
    "aws-iso-e",
    "aws-iso-f",
];

fn catalog_partition(region_name: &str) -> &str {
    if region_name.starts_with("cn-") {
        "aws-cn"
    } else if region_name.starts_with("us-gov-") {
        "aws-us-gov"
    } else if region_name.starts_with("eusc-") {
        "aws-eusc"
    } else {
        "aws"
    }
}

fn parse_region(region_name: &str) -> Result<Region, String> {
    Region::parse(region_name).map_err(|error| format!("{region_name}: {error}"))
}

fn regional_arn(partition: &str, region_name: &str) -> String {
    format!("arn:{partition}:cloudformation:{region_name}:111122223333:stack/app/id")
}

fn check_supported_region(partition: &str, region_name: &str, empty: &Value) -> Result<(), String> {
    let scope = parse_region(region_name)?;
    let arn = regional_arn(partition, region_name);
    let id = StackId::parse(&arn).map_err(|error| format!("{arn}: {error}"))?;
    check_equal(id.as_str(), arn.as_str())?;
    let summary = stack_record(&arn, "CREATE_COMPLETE");
    let record = parse_stack(&summary, scope.clone()).map_err(|error| format!("{arn}: {error}"))?;
    check_equal(
        stack_observation(&record),
        (
            arn.as_str(),
            region_name,
            &StackStatus::CreateComplete,
            CAPTURED_FIELDS,
        ),
    )?;
    let capture = captured_page(vec![summary], Some(Value::Null));
    let page = parse_stack_list_response(&capture, scope.clone())
        .map_err(|error| format!("{arn}: {error}"))?;
    check_single_stack_page(&page, &arn, region_name, &StackStatus::CreateComplete, None)?;

    let empty_page = parse_stack_list_response(empty, scope.clone())
        .map_err(|error| format!("empty capture in {region_name}: {error}"))?;
    check_equal(empty_page.records().len(), 0)?;
    check_equal(empty_page.next_token(), None)?;

    for other in PARTITIONS.into_iter().filter(|other| *other != partition) {
        let next_arn = regional_arn(other, region_name);
        check_equal(
            StackId::parse(&next_arn),
            Err(StackParseError::MalformedStackId),
        )
        .map_err(|error| format!("{next_arn}: {error}"))?;
        let next_capture = captured_page(vec![stack_record(&next_arn, "CREATE_COMPLETE")], None);
        check_equal(
            parse_stack_list_response(&next_capture, scope.clone()),
            Err(StackParseError::MalformedStackId),
        )
        .map_err(|error| format!("{next_arn} in {region_name}: {error}"))?;
    }
    Ok(())
}

#[test]
fn parse_stack_list_response_accepts_only_matching_partitions_for_known_regions()
-> Result<(), String> {
    let mut catalog = REGION_REPORT
        .lines()
        .filter_map(|line| line.strip_prefix("cloudformation\tcloudformation\t"))
        .map(|region_name| (catalog_partition(region_name), region_name))
        .peekable();
    if catalog.peek().is_none() {
        return Err("catalog has no CloudFormation regions".to_owned());
    }

    let empty = captured_page(Vec::new(), None);
    for (partition, region_name) in catalog.chain(ISOLATED_REGIONS) {
        check_supported_region(partition, region_name, &empty)?;
    }
    Ok(())
}

fn check_unsupported_region(
    partition: &str,
    region_name: &str,
    empty: &Value,
) -> Result<(), String> {
    let scope = parse_region(region_name)?;
    let arn = regional_arn(partition, region_name);
    check_equal(StackId::parse(&arn), Err(StackParseError::MalformedStackId))
        .map_err(|error| format!("{arn}: {error}"))?;
    let summary = stack_record(&arn, "DELETE_COMPLETE");
    check_equal(
        parse_stack(&summary, scope.clone()),
        Err(StackParseError::MalformedStackId),
    )
    .map_err(|error| format!("stack {arn} in {region_name}: {error}"))?;
    let capture = captured_page(vec![summary], None);
    check_equal(
        parse_stack_list_response(&capture, scope.clone()),
        Err(StackParseError::MalformedStackId),
    )
    .map_err(|error| format!("{arn} in {region_name}: {error}"))?;
    check_equal(
        parse_stack_list_response(empty, scope),
        Err(StackParseError::InvalidCaptureRegion),
    )
    .map_err(|error| format!("empty capture in {region_name}: {error}"))
}

#[test]
fn parse_stack_list_rejects_matching_invalid_region_after_success_and_recovers()
-> Result<(), String> {
    let scope = parse_region("us-east-1")?;
    let initial = captured_page(
        vec![stack_record(STACK_ID, "CREATE_COMPLETE")],
        Some(Value::String("resume".to_owned())),
    );
    let initial_page =
        parse_stack_list_response(&initial, scope.clone()).map_err(|error| error.to_string())?;
    check_single_stack_page(
        &initial_page,
        STACK_ID,
        "us-east-1",
        &StackStatus::CreateComplete,
        Some("resume"),
    )?;

    let recovered_id = stack_arn("recovered", "after-invalid-region");
    let recovery = captured_page(vec![stack_record(&recovered_id, "CREATE_COMPLETE")], None);
    let empty = captured_page(Vec::new(), None);
    for (partition, region_name) in [
        ("aws", "us--east-1"),
        ("aws", "zz-east-1"),
        ("aws", "zz-north-1"),
        ("aws", "us-west-99"),
        ("aws-cn", "cn-unknown-1"),
        ("aws-cn", "cn-south-1"),
        ("aws-us-gov", "us-gov-unknown-1"),
        ("aws-us-gov", "us-gov-north-1"),
        ("aws-eusc", "eusc-de-east-2"),
        ("aws-iso", "us-iso-east-2"),
        ("aws-iso-b", "us-isob-east-2"),
        ("aws-iso-e", "eu-isoe-west-2"),
        ("aws-iso-f", "us-isof-south-2"),
    ] {
        check_unsupported_region(partition, region_name, &empty)?;
        let recovered_page = parse_stack_list_response(&recovery, scope.clone())
            .map_err(|error| error.to_string())?;
        check_single_stack_page(
            &recovered_page,
            &recovered_id,
            "us-east-1",
            &StackStatus::CreateComplete,
            None,
        )?;
    }

    check_equal(parse_stack_list_response(&initial, scope), Ok(initial_page))
}

#[test]
fn parse_stack_list_rejects_empty_global_capture_and_recovers() -> Result<(), String> {
    let empty = captured_page(Vec::new(), None);
    check_equal(
        parse_stack_list_response(&empty, Region::Global),
        Err(StackParseError::InvalidCaptureRegion),
    )?;
    let recovered = parse_stack_list_response(&empty, parse_region("us-east-1")?)
        .map_err(|error| error.to_string())?;
    check_equal(recovered.records().len(), 0)?;
    check_equal(recovered.next_token(), None)
}
