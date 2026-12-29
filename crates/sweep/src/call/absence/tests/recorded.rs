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

use super::*;
use inventory_engine::limiter::ApiError;
use inventory_sdk_runtime::SdkServiceError;

fn classify_at(
    plan: &CallablePlan<'_>,
    status: http::StatusCode,
    code: Option<&str>,
    message: &str,
    account: &str,
    region: &str,
) -> Result<ValidatedResponse, ApiError> {
    super::super::classify(plan, service_error(status, code, message), account, region)
}

fn assert_absence(
    plan: &CallablePlan<'_>,
    status: http::StatusCode,
    code: &str,
    message: &str,
) -> TestResult {
    assert_absence_for_scope(plan, status, code, message, ACCOUNT, REGION)
}

fn assert_absence_for_scope(
    plan: &CallablePlan<'_>,
    status: http::StatusCode,
    code: &str,
    message: &str,
    account: &str,
    region: &str,
) -> TestResult {
    let answer = classify_at(plan, status, Some(code), message, account, region)?.decode();
    assert!(matches!(answer, Err(SweepError::Absent(actual)) if actual == message));
    Ok(())
}

fn assert_family_absences(
    service: &str,
    version: &str,
    status: http::StatusCode,
    operations: &[&str],
    code: &str,
    message: &str,
    account: &str,
    region: &str,
) -> TestResult {
    let compiled = fixture::compile(service, version, operations)?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    for operation in operations {
        let plan = catalog.lookup(service, operation).ok_or("plan absent")?;
        assert_absence_for_scope(plan, status, code, message, account, region)?;
    }
    Ok(())
}

type ProviderAbsenceCase = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);

const PROVIDER_ABSENCE_CASES: &[ProviderAbsenceCase] = &[
    (
        "billingconductor",
        "2021-07-30",
        "ListBillingGroups",
        "AccessDeniedException",
        "Account 000000000000 is not authorized to call ListBillingGroups. Only payer account is authorized",
        "000000000000",
        "us-east-1",
    ),
    (
        "fms",
        "2018-01-01",
        "ListPolicies",
        "AccessDeniedException",
        "No default admin could be found for account 000000000000 in Region us-east-1",
        "000000000000",
        "us-east-1",
    ),
    (
        "macie2",
        "2020-01-01",
        "ListMembers",
        "AccessDeniedException",
        "Macie is not enabled.",
        "000000000000",
        "us-east-1",
    ),
    (
        "securityhub",
        "2018-10-26",
        "DescribeHub",
        "InvalidAccessException",
        "Account 000000000000 is not subscribed to Security Hub CSPM in Region us-east-1",
        "000000000000",
        "us-east-1",
    ),
    (
        "snow-device-management",
        "2021-08-04",
        "ListDevices",
        "AccessDeniedException",
        "No devices found in this region.",
        "000000000000",
        "us-east-1",
    ),
    (
        "securitylake",
        "2018-05-10",
        "ListSubscribers",
        "ResourceNotFoundException",
        "The request failed because Security Lake isn't enabled for your account in any Regions. Enable Security Lake for your account and then try again.",
        "000000000000",
        "us-east-1",
    ),
    (
        "elasticache",
        "2015-02-02",
        "DescribeCacheSecurityGroups",
        "InvalidParameterValue",
        "Use of cache security groups is not permitted in this API version for your account.",
        "000000000000",
        "us-east-1",
    ),
    (
        "redshift",
        "2012-12-01",
        "DescribeClusterSecurityGroups",
        "InvalidParameterValue",
        "Amazon Redshift has discontinued cluster security groups. For security group configuration, associate VPC security groups when creating or modifying your cluster.",
        "000000000000",
        "us-east-1",
    ),
    (
        "dynamodb",
        "2012-08-10",
        "DescribeTableReplicaAutoScaling",
        "ResourceNotFoundException",
        "Global table with name: example not found",
        "000000000000",
        "us-east-1",
    ),
    (
        "device-farm",
        "2015-06-23",
        "ListVPCEConfigurations",
        "ServiceAccountException",
        "Account not allowlisted for VPCE usage",
        "000000000000",
        "us-east-1",
    ),
    (
        "quicksight",
        "2018-04-01",
        "ListAnalyses",
        "UnsupportedUserEditionException",
        "Account 294022175841 is not subscribed for QuickSight",
        "294022175841",
        "us-east-2",
    ),
];

fn operations_with_producer<'a>(service: &str, operation: &'a str) -> Vec<&'a str> {
    match (service, operation) {
        ("iam", "GetLoginProfile") => vec!["ListUsers", operation],
        ("dynamodb", "DescribeTableReplicaAutoScaling") => vec!["ListTables", operation],
        _ => vec![operation],
    }
}

fn assert_provider_absence_case(
    (service, version, operation, code, message, account, region): ProviderAbsenceCase,
) -> TestResult {
    let operations = operations_with_producer(service, operation);
    let compiled = fixture::compile(service, version, &operations)?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog.lookup(service, operation).ok_or("plan absent")?;
    assert_absence_for_scope(
        plan,
        http::StatusCode::FORBIDDEN,
        code,
        message,
        account,
        region,
    )?;
    assert!(matches!(
        classify_at(
            plan,
            http::StatusCode::FORBIDDEN,
            Some(code),
            "unrelated provider denial",
            account,
            region,
        ),
        Err(ApiError::Denied(_)) | Err(ApiError::Permanent(_))
    ));
    Ok(())
}

type CodeOnlyCase = (
    &'static str,
    &'static str,
    &'static str,
    u16,
    &'static str,
    &'static str,
);

const CODE_ONLY_CASES: &[CodeOnlyCase] = &[
    (
        "iam",
        "2010-05-08",
        "GetLoginProfile",
        404,
        "NoSuchEntity",
        "profile absent",
    ),
    (
        "mgn",
        "2020-02-26",
        "DescribeSourceServers",
        400,
        "UninitializedAccountException",
        "not initialized",
    ),
    (
        "ec2",
        "2016-11-15",
        "DescribeSpotDatafeedSubscription",
        400,
        "InvalidSpotDatafeed.NotFound",
        "no subscription",
    ),
    (
        "resource-explorer-2",
        "2022-07-28",
        "GetIndex",
        404,
        "ResourceNotFoundException",
        "index absent",
    ),
    (
        "compute-optimizer",
        "2019-11-01",
        "DescribeRecommendationExportJobs",
        403,
        "OptInRequiredException",
        "not opted in",
    ),
    (
        "compute-optimizer-automation",
        "2025-09-22",
        "ListAutomationRules",
        403,
        "OptInRequiredException",
        "not registered",
    ),
    (
        "s3-control",
        "2018-08-20",
        "GetAccessGrantsInstance",
        404,
        "AccessGrantsInstanceNotExistsError",
        "instance absent",
    ),
    (
        "s3-control",
        "2018-08-20",
        "ListAccessGrants",
        404,
        "AccessGrantsInstanceNotExistsError",
        "instance absent",
    ),
    (
        "s3-control",
        "2018-08-20",
        "ListAccessGrantsLocations",
        404,
        "AccessGrantsInstanceNotExistsError",
        "instance absent",
    ),
    (
        "drs",
        "2020-02-26",
        "DescribeSourceServers",
        400,
        "UninitializedAccountException",
        "not initialized",
    ),
];

#[path = "recorded/part1.rs"]
mod part1;
#[path = "recorded/part2.rs"]
mod part2;
