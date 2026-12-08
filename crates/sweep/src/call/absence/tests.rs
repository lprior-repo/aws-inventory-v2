mod iam;
mod live_account;
mod recorded;
use super::*;
use crate::consumer_fixture as fixture;
use http::{HeaderMap, StatusCode};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_sdk_runtime::SdkServiceError;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

const ACCOUNT: &str = "000000000000";
const REGION: &str = "us-east-1";

fn service_error(status: StatusCode, code: Option<&str>, message: &str) -> SdkServiceError {
    SdkServiceError::new(
        Some(status),
        code.map(str::to_owned),
        message,
        HeaderMap::new(),
    )
}

fn validate_status(
    plan: &CallablePlan<'_>,
    error: SdkServiceError,
) -> Result<ValidatedResponse, inventory_engine::limiter::ApiError> {
    super::classify(plan, error, ACCOUNT, REGION, false)
}

const ABSENT: &[(&str, &str, &str)] = &[
    ("iam", "GetLoginProfile", "NoSuchEntity"),
    (
        "organizations",
        "ListAccounts",
        "AWSOrganizationsNotInUseException",
    ),
    (
        "organizations",
        "DescribeResourcePolicy",
        "ResourcePolicyNotFoundException",
    ),
    (
        "organizations",
        "ListDelegatedServicesForAccount",
        "AccountNotRegisteredException",
    ),
    (
        "organizations",
        "DescribeEffectivePolicy",
        "EffectivePolicyNotFoundException",
    ),
    (
        "mgn",
        "DescribeSourceServers",
        "UninitializedAccountException",
    ),
    (
        "drs",
        "DescribeSourceServers",
        "UninitializedAccountException",
    ),
    (
        "compute-optimizer",
        "DescribeRecommendationExportJobs",
        "OptInRequiredException",
    ),
    (
        "compute-optimizer-automation",
        "ListAutomationRules",
        "OptInRequiredException",
    ),
    (
        "ec2",
        "DescribeSpotDatafeedSubscription",
        "InvalidSpotDatafeed.NotFound",
    ),
    (
        "resource-explorer-2",
        "GetIndex",
        "ResourceNotFoundException",
    ),
    (
        "s3-control",
        "GetAccessGrantsInstance",
        "AccessGrantsInstanceNotExistsError",
    ),
    (
        "s3-control",
        "ListAccessGrants",
        "AccessGrantsInstanceNotExistsError",
    ),
    (
        "s3-control",
        "ListAccessGrantsLocations",
        "AccessGrantsInstanceNotExistsError",
    ),
    (
        "application-discovery-service",
        "DescribeExportConfigurations",
        "HomeRegionNotSetException",
    ),
];
const FAILURES: &[(&str, &str, &str)] = &[
    ("iam", "GetLoginProfile", "AccessDenied"),
    ("iam", "GetLoginProfile", "ServiceFailure"),
    ("iam", "GetLoginProfile", "ResourceNotFoundException"),
    ("iam", "GetUser", "NoSuchEntity"),
    (
        "organizations",
        "DescribeResourcePolicy",
        "AccessDeniedException",
    ),
    ("organizations", "DescribePolicy", "PolicyNotFoundException"),
    (
        "organizations",
        "DescribeAccount",
        "AccountNotFoundException",
    ),
    (
        "resource-explorer-2",
        "GetView",
        "ResourceNotFoundException",
    ),
    (
        "securitylake",
        "ListSubscribers",
        "ResourceNotFoundException",
    ),
    ("securityhub", "DescribeHub", "InvalidAccessException"),
    ("macie2", "ListMembers", "AccessDeniedException"),
    (
        "ec2",
        "DescribeTrunkInterfaceAssociations",
        "OperationNotPermitted",
    ),
    (
        "s3-control",
        "GetAccessGrant",
        "AccessGrantsInstanceNotExistsError",
    ),
    (
        "controltower",
        "ListEnabledControls",
        "ResourceNotFoundException",
    ),
    (
        "application-discovery-service",
        "DescribeExportConfigurations",
        "AccessDeniedException",
    ),
];

#[test]
fn given_absent_features_when_classified_then_specific_codes_are_empty() {
    for &(service, operation, code) in ABSENT {
        assert!(known(service, operation, code), "{service} {operation}");
    }
}

#[test]
fn given_missing_resources_or_access_denied_when_classified_then_failures_remain() {
    for &(service, operation, code) in FAILURES {
        assert!(!known(service, operation, code), "{service} {operation}");
    }
}

#[test]
fn given_child_target_not_found_when_classified_then_scope_is_absent_not_failed() -> TestResult {
    let compiled = fixture::compile("iam", "2010-05-08", &["ListUsers", "GetLoginProfile"])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("iam", "GetLoginProfile")
        .ok_or("profile plan missing")?;
    let deleted = service_error(
        StatusCode::NOT_FOUND,
        Some("ResourceNotFoundException"),
        "deleted between list and describe",
    );
    let child = super::classify(plan, deleted.clone(), ACCOUNT, REGION, true)?.decode();
    assert!(
        matches!(child, Err(SweepError::Absent(reason)) if reason == "deleted between list and describe")
    );
    assert!(matches!(
        super::classify(plan, deleted, ACCOUNT, REGION, false),
        Err(inventory_engine::limiter::ApiError::Permanent(_))
    ));

    let ec2 = service_error(
        StatusCode::BAD_REQUEST,
        Some("InvalidInstanceID.NotFound"),
        "instance gone",
    );
    let child = super::classify(plan, ec2.clone(), ACCOUNT, REGION, true)?.decode();
    assert!(matches!(child, Err(SweepError::Absent(reason)) if reason == "instance gone"));
    assert!(matches!(
        super::classify(plan, ec2, ACCOUNT, REGION, false),
        Err(inventory_engine::limiter::ApiError::Permanent(_))
    ));

    let rds = service_error(
        StatusCode::NOT_FOUND,
        Some("DBInstanceNotFound"),
        "database gone",
    );
    let child = super::classify(plan, rds, ACCOUNT, REGION, true)?.decode();
    assert!(matches!(child, Err(SweepError::Absent(reason)) if reason == "database gone"));

    assert!(matches!(
        super::classify(
            plan,
            service_error(StatusCode::FORBIDDEN, Some("AccessDenied"), "denied"),
            ACCOUNT,
            REGION,
            true,
        ),
        Err(inventory_engine::limiter::ApiError::Denied(_))
    ));
    assert!(matches!(
        super::classify(
            plan,
            service_error(
                StatusCode::BAD_REQUEST,
                Some("ValidationException"),
                "bad input",
            ),
            ACCOUNT,
            REGION,
            true,
        ),
        Err(inventory_engine::limiter::ApiError::Permanent(_))
    ));
    assert!(matches!(
        super::classify(
            plan,
            service_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                Some("ResourceNotFoundException"),
                "not a missing target",
            ),
            ACCOUNT,
            REGION,
            true,
        ),
        Err(inventory_engine::limiter::ApiError::Transient(_))
    ));
    Ok(())
}

#[test]
fn given_organizations_not_in_use_when_sdk_error_finishes_then_absence_retains_reason() -> TestResult
{
    let compiled = fixture::compile("organizations", "2016-11-28", &["ListAccounts"])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("organizations", "ListAccounts")
        .ok_or("plan absent")?;
    let error = service_error(
        StatusCode::BAD_REQUEST,
        Some("AWSOrganizationsNotInUseException"),
        "Organizations is not in use",
    );
    let answer = validate_status(plan, error)?.decode();
    assert!(
        matches!(answer, Err(SweepError::Absent(reason)) if reason == "Organizations is not in use")
    );
    assert!(matches!(
        validate_status(
            plan,
            service_error(
                StatusCode::FORBIDDEN,
                Some("AccessDeniedException"),
                "not authorized",
            ),
        ),
        Err(inventory_engine::limiter::ApiError::Denied(_))
    ));
    Ok(())
}
