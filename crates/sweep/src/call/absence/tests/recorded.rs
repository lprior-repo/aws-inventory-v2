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
    let answer =
        validate_status(plan, service_error(status, Some(code), message))?.decode(plan, false);
    assert!(matches!(answer, Err(SweepError::Absent(actual)) if actual == message));
    Ok(())
}

#[test]
fn given_retryable_sdk_errors_when_classified_then_retry_and_terminal_outcomes_are_preserved(
) -> TestResult {
    let compiled = fixture::compile("fms", "2018-01-01", &["ListPolicies"])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog.lookup("fms", "ListPolicies").ok_or("plan absent")?;
    assert!(matches!(
        validate_status(
            plan,
            service_error(
                http::StatusCode::TOO_MANY_REQUESTS,
                Some("AccessDeniedException"),
                "retry this request",
            ),
        ),
        Err(ApiError::Throttled(message)) if message == "retry this request"
    ));
    assert!(matches!(
        validate_status(
            plan,
            service_error(
                http::StatusCode::INTERNAL_SERVER_ERROR,
                Some("NewServerFailure"),
                "try again",
            ),
        ),
        Err(ApiError::Transient(message)) if message == "try again"
    ));
    assert!(matches!(
        validate_status(plan, SdkServiceError::from_api_error(ApiError::Cancelled)),
        Err(ApiError::Cancelled)
    ));
    assert!(matches!(
        validate_status(
            plan,
            SdkServiceError::invalid_input("invalid request shape"),
        ),
        Err(ApiError::Permanent(message)) if message == "invalid request shape"
    ));
    Ok(())
}
#[tokio::test]
async fn given_transient_sdk_failure_then_success_when_executed_then_retry_is_bounded()
-> Result<(), ApiError> {
    let executor = inventory_engine::limiter::ApiExecutor::new(
        inventory_engine::limiter::ExecutorConfig {
            max_attempts: 2,
            max_backoff_ms: 1,
            ..inventory_engine::limiter::ExecutorConfig::default()
        },
    )?;
    let attempts = std::sync::atomic::AtomicUsize::new(0);
    let result = executor
        .execute("account/service", || {
            let attempt = attempts.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            async move {
                if attempt == 0 {
                    Err(ApiError::Transient("temporary server failure".into()))
                } else {
                    Ok(17)
                }
            }
        })
        .await?;
    assert_eq!(result, 17);
    assert_eq!(attempts.load(std::sync::atomic::Ordering::Relaxed), 2);
    Ok(())
}

#[test]
fn given_provider_error_codes_when_structured_messages_match_then_only_reviewed_absences_are_empty(
) -> TestResult {
    let cases = [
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
    for (service, version, operation, code, message, account, region) in cases {
        let compiled = fixture::compile(service, version, &[operation])?;
        let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
        let plan = catalog.lookup(service, operation).ok_or("plan absent")?;
        assert_absence(plan, http::StatusCode::FORBIDDEN, code, message)?;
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
    }
    Ok(())
}

#[test]
fn given_scoped_error_messages_when_account_or_region_differs_then_provider_denial_is_preserved(
) -> TestResult {
    for (service, version, operation, code, message) in [
        (
            "billingconductor",
            "2021-07-30",
            "ListBillingGroups",
            "AccessDeniedException",
            "Account 111111111111 is not authorized to call ListBillingGroups. Only payer account is authorized",
        ),
        (
            "fms",
            "2018-01-01",
            "ListPolicies",
            "AccessDeniedException",
            "No default admin could be found for account 111111111111 in Region us-west-2",
        ),
    ] {
        let compiled = fixture::compile(service, version, &[operation])?;
        let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
        let plan = catalog.lookup(service, operation).ok_or("plan absent")?;
        assert!(matches!(
            classify_at(
                plan,
                http::StatusCode::FORBIDDEN,
                Some(code),
                message,
                "000000000000",
                "us-east-1",
            ),
            Err(ApiError::Denied(_))
        ));
    }
    Ok(())
}

#[test]
fn given_known_error_code_when_sdk_status_is_not_client_error_then_scope_is_not_absent(
) -> TestResult {
    let compiled = fixture::compile("drs", "2020-02-26", &["DescribeSourceServers"])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("drs", "DescribeSourceServers")
        .ok_or("plan absent")?;
    assert!(matches!(
        validate_status(
            plan,
            service_error(
                http::StatusCode::SERVICE_UNAVAILABLE,
                Some("UninitializedAccountException"),
                "not initialized",
            ),
        ),
        Err(ApiError::Transient(message)) if message == "not initialized"
    ));
    assert!(matches!(
        validate_status(
            plan,
            service_error(
                http::StatusCode::FOUND,
                Some("UninitializedAccountException"),
                "not initialized",
            ),
        ),
        Err(ApiError::Permanent(message)) if message == "not initialized"
    ));
    Ok(())
}
