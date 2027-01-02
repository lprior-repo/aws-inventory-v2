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
    super::classify(plan, error, ACCOUNT, REGION)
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

#[test]
fn customer_profiles_masked_denial_is_not_authoritative_absence() -> TestResult {
    let compiled = fixture::compile(
        "customer-profiles",
        "2020-08-15",
        &["ListDomains", "GetDomain"],
    )?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("customer-profiles", "GetDomain")
        .ok_or("GetDomain plan missing")?;
    let error = service_error(
        StatusCode::NOT_FOUND,
        Some("ResourceNotFoundException"),
        "The requested resource does not exist, or you do not have access to it.",
    );
    assert!(matches!(
        validate_status(plan, error),
        Err(inventory_engine::limiter::ApiError::Permanent(_))
    ));
    Ok(())
}

#[test]
fn quicksight_approval_policy_absence_requires_a_specific_denial() {
    let service = "quicksight";
    let operation = "ListApprovalPolicies";
    let code = "AccessDeniedException";
    let disabled = "Governance approval workflows is not enabled for this account.";
    assert_eq!(
        messages::verdict(
            messages::ServiceOperationCode {
                service,
                operation,
                code,
            },
            disabled,
            messages::AccountRegion {
                account: ACCOUNT,
                region: REGION,
            },
        ),
        Some(Verdict::Absent)
    );
    for (source, action, reason, message) in [
        (service, operation, code, "not authorized"),
        (service, operation, "ValidationException", disabled),
        (service, "ListActionConnectors", code, disabled),
        ("other", operation, code, disabled),
    ] {
        assert_eq!(
            messages::verdict(
                messages::ServiceOperationCode {
                    service: source,
                    operation: action,
                    code: reason,
                },
                message,
                messages::AccountRegion {
                    account: ACCOUNT,
                    region: REGION,
                },
            ),
            None
        );
    }
}
