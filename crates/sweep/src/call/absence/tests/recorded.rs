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

#[test]
fn given_retryable_sdk_errors_when_classified_then_retry_and_terminal_outcomes_are_preserved()
-> TestResult {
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
    let executor =
        inventory_engine::limiter::ApiExecutor::new(inventory_engine::limiter::ExecutorConfig {
            max_attempts: 2,
            max_backoff_ms: 1,
            ..inventory_engine::limiter::ExecutorConfig::default()
        })?;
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

#[test]
fn given_provider_error_codes_when_structured_messages_match_then_only_reviewed_absences_are_empty()
-> TestResult {
    for &case in PROVIDER_ABSENCE_CASES {
        assert_provider_absence_case(case)?;
    }
    Ok(())
}
#[test]
fn given_remaining_fms_macie_and_securityhub_messages_when_classified_then_absent() -> TestResult {
    assert_family_absences(
        "fms",
        "2018-01-01",
        http::StatusCode::BAD_REQUEST,
        &[
            "GetNotificationChannel",
            "ListAppsLists",
            "ListProtocolsLists",
            "ListResourceSets",
            "ListPolicies",
        ],
        "AccessDeniedException",
        "No default admin could be found for account 000000000000 in Region us-east-1",
        ACCOUNT,
        REGION,
    )?;
    assert_family_absences(
        "macie2",
        "2020-01-01",
        http::StatusCode::FORBIDDEN,
        &["ListCustomDataIdentifiers"],
        "AccessDeniedException",
        "Macie is not enabled.",
        ACCOUNT,
        REGION,
    )?;
    assert_family_absences(
        "securityhub",
        "2018-10-26",
        http::StatusCode::UNAUTHORIZED,
        &[
            "DescribeActionTargets",
            "DescribeHub",
            "GetEnabledStandards",
            "ListAutomationRules",
            "ListFindingAggregators",
            "ListMembers",
        ],
        "InvalidAccessException",
        "Account 000000000000 is not subscribed to Security Hub CSPM in Region us-east-1",
        ACCOUNT,
        REGION,
    )?;
    Ok(())
}

#[test]
fn given_captured_cspm_disabled_and_quicksight_messages_when_matched_then_absent() -> TestResult {
    assert_family_absences(
        "securityhub",
        "2018-10-26",
        http::StatusCode::UNAUTHORIZED,
        &[
            "DescribeActionTargets",
            "DescribeHub",
            "GetEnabledStandards",
            "GetInsights",
            "ListAutomationRules",
            "ListEnabledProductsForImport",
            "ListFindingAggregators",
        ],
        "InvalidAccessException",
        "Account 294022175841 is not subscribed to AWS Security Hub CSPM",
        "294022175841",
        REGION,
    )?;
    assert_family_absences(
        "quicksight",
        "2018-04-01",
        http::StatusCode::FORBIDDEN,
        &[
            "ListDashboards",
            "ListFolders",
            "ListTemplates",
            "ListThemes",
        ],
        "UnsupportedUserEditionException",
        "Account 294022175841 is not subscribed for QuickSight",
        "294022175841",
        "us-east-2",
    )?;
    Ok(())
}

#[test]
fn given_remaining_billingconductor_messages_when_matched_then_absent() -> TestResult {
    for operation in [
        "ListCustomLineItems",
        "ListPricingPlans",
        "ListPricingRules",
    ] {
        let message = format!(
            "Account {ACCOUNT} is not authorized to call {operation}. Only payer account is authorized"
        );
        let compiled = fixture::compile("billingconductor", "2021-07-30", &[operation])?;
        let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
        let plan = catalog
            .lookup("billingconductor", operation)
            .ok_or("Billing Conductor plan absent")?;
        assert_absence(
            plan,
            http::StatusCode::FORBIDDEN,
            "AccessDeniedException",
            &message,
        )?;
    }
    Ok(())
}

#[test]
fn given_scoped_error_messages_when_account_or_region_differs_then_provider_denial_is_preserved()
-> TestResult {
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
        (
            "securityhub",
            "2018-10-26",
            "DescribeHub",
            "InvalidAccessException",
            "Account 111111111111 is not subscribed to Security Hub CSPM in Region us-west-2",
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
fn given_known_error_code_when_sdk_status_is_not_client_error_then_scope_is_not_absent()
-> TestResult {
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

#[test]
fn given_recorded_code_only_absences_when_status_matches_then_scope_is_absent() -> TestResult {
    for &(service, version, operation, status, code, message) in CODE_ONLY_CASES {
        let operations = operations_with_producer(service, operation);
        let compiled = fixture::compile(service, version, &operations)?;
        let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
        let plan = catalog.lookup(service, operation).ok_or("plan absent")?;
        assert_absence(plan, http::StatusCode::from_u16(status)?, code, message)?;
    }
    Ok(())
}

#[test]
fn given_govcloud_not_found_when_account_is_unlinked_then_only_that_account_is_absent() -> TestResult
{
    let compiled = fixture::compile("account", "2021-02-01", &["GetGovCloudAccountInformation"])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("account", "GetGovCloudAccountInformation")
        .ok_or("GovCloud plan absent")?;
    let message = "No GovCloud account is linked to account 000000000000";
    assert_absence(
        plan,
        http::StatusCode::NOT_FOUND,
        "ResourceNotFoundException",
        message,
    )?;
    assert!(matches!(
        classify_at(
            plan,
            http::StatusCode::NOT_FOUND,
            Some("ResourceNotFoundException"),
            message,
            "111111111111",
            REGION,
        ),
        Err(ApiError::Permanent(_))
    ));
    Ok(())
}

#[test]
fn given_security_lake_disabled_message_when_status_is_404_then_subscribers_are_absent()
-> TestResult {
    let compiled = fixture::compile("securitylake", "2018-05-10", &["ListSubscribers"])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("securitylake", "ListSubscribers")
        .ok_or("plan absent")?;
    assert_absence(
        plan,
        http::StatusCode::NOT_FOUND,
        "ResourceNotFoundException",
        "The request failed because Security Lake isn't enabled for your account in any Regions. Enable Security Lake for your account and then try again.",
    )
}

#[test]
fn given_securityhub_not_subscribed_message_when_account_differs_then_denial_is_preserved()
-> TestResult {
    let compiled = fixture::compile("securityhub", "2018-10-26", &["ListConnectors"])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("securityhub", "ListConnectors")
        .ok_or("plan absent")?;
    let message = "Account 294022175841 is not subscribed to AWS Security Hub";
    let matching_account = classify_at(
        plan,
        http::StatusCode::UNAUTHORIZED,
        Some("InvalidAccessException"),
        message,
        "294022175841",
        REGION,
    )?
    .decode();
    assert!(matches!(
        matching_account,
        Err(SweepError::Absent(reason)) if reason == message
    ));
    assert!(matches!(
        classify_at(
            plan,
            http::StatusCode::UNAUTHORIZED,
            Some("InvalidAccessException"),
            message,
            "000000000000",
            REGION,
        ),
        Err(ApiError::Denied(_))
    ));
    Ok(())
}

#[test]
fn given_chime_voice_connector_groups_not_permitted_when_classified_then_operation_is_unsupported()
-> TestResult {
    let compiled = fixture::compile(
        "chime-sdk-voice",
        "2022-08-03",
        &["ListVoiceConnectorGroups"],
    )?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("chime-sdk-voice", "ListVoiceConnectorGroups")
        .ok_or("Chime plan absent")?;
    assert!(matches!(
        classify_at(
            plan,
            http::StatusCode::FORBIDDEN,
            Some("ForbiddenException"),
            "Request is not permitted",
            ACCOUNT,
            REGION,
        ),
        Err(ApiError::UnsupportedType(_))
    ));
    Ok(())
}

#[test]
fn given_fms_near_match_messages_when_classified_then_denial_is_preserved() -> TestResult {
    let compiled = fixture::compile("fms", "2018-01-01", &["ListPolicies"])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("fms", "ListPolicies")
        .ok_or("FMS plan absent")?;
    for message in [
        "No default admin could be found for account 123456789012 in Region us-east-1 (access denied)",
        "No default admin could be found for account 1234567890123 in Region us-east-1",
        "No default admin could be found for account 123456789012 in Region us-east-10",
    ] {
        assert!(matches!(
            classify_at(
                plan,
                http::StatusCode::BAD_REQUEST,
                Some("AccessDeniedException"),
                message,
                "123456789012",
                "us-east-1",
            ),
            Err(ApiError::Denied(_))
        ));
    }
    Ok(())
}

#[test]
fn given_macie_absence_message_when_status_is_500_then_scope_is_transient() -> TestResult {
    let compiled = fixture::compile("macie2", "2020-01-01", &["ListMembers"])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("macie2", "ListMembers")
        .ok_or("Macie plan absent")?;
    assert!(matches!(
        classify_at(
            plan,
            http::StatusCode::INTERNAL_SERVER_ERROR,
            Some("AccessDeniedException"),
            "Macie is not enabled.",
            ACCOUNT,
            REGION,
        ),
        Err(ApiError::Transient(_))
    ));
    Ok(())
}

#[test]
fn given_timestream_ambiguous_service_when_server_error_then_only_unknown_codes_are_transient()
-> TestResult {
    let bytes = crate::execution::test_catalog::compile(
        "timestream-query",
        "2018-11-01",
        &["DescribeEndpoints", "ListScheduledQueries"],
        None,
        |_, _| Ok(()),
    )?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let plan = catalog
        .lookup("timestream-query", "DescribeEndpoints")
        .ok_or("Timestream plan absent")?;
    assert!(matches!(
        classify_at(
            plan,
            http::StatusCode::INTERNAL_SERVER_ERROR,
            Some("AmbiguousService"),
            "ambiguous route",
            ACCOUNT,
            REGION,
        ),
        Err(ApiError::Permanent(_))
    ));
    assert!(matches!(
        classify_at(
            plan,
            http::StatusCode::INTERNAL_SERVER_ERROR,
            Some("NewServerFailure"),
            "new failure",
            ACCOUNT,
            REGION,
        ),
        Err(ApiError::Transient(_))
    ));
    Ok(())
}

#[test]
fn given_conflicting_macie_error_codes_when_classified_then_absence_message_stays_denied()
-> TestResult {
    let compiled = fixture::compile("macie2", "2020-01-01", &["ListMembers"])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("macie2", "ListMembers")
        .ok_or("Macie plan absent")?;
    let mut headers = http::HeaderMap::new();
    headers.insert(
        "x-amzn-errortype",
        http::HeaderValue::from_static("OtherException"),
    );
    let disagreement = SdkServiceError::new(
        Some(http::StatusCode::FORBIDDEN),
        Some("AccessDeniedException".to_owned()),
        "Macie is not enabled.",
        headers,
    );
    assert!(matches!(
        validate_status(plan, disagreement),
        Err(ApiError::Denied(_))
    ));

    let mut duplicate_headers = http::HeaderMap::new();
    duplicate_headers.append(
        "x-amzn-errortype",
        http::HeaderValue::from_static("AccessDeniedException"),
    );
    duplicate_headers.append(
        "x-amzn-errortype",
        http::HeaderValue::from_static("ResourceNotFoundException"),
    );
    let duplicate = SdkServiceError::new(
        Some(http::StatusCode::FORBIDDEN),
        None,
        "HTTP 403 Forbidden: invalid response: invalid service error code",
        duplicate_headers,
    );
    assert!(matches!(
        validate_status(plan, duplicate),
        Err(ApiError::Denied(reason))
            if reason == "HTTP 403 Forbidden: invalid response: invalid service error code"
    ));
    Ok(())
}

#[test]
fn given_agent_registry_unknown_route_when_classified_then_operation_is_unsupported() -> TestResult
{
    let operations = ["ListPublishers", "ListPublisherAssociations"];
    let compiled = fixture::compile("agent-registry-control", "2025-12-01", &operations)?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    for operation in operations {
        let plan = catalog
            .lookup("agent-registry-control", operation)
            .ok_or("agent registry plan absent")?;
        assert!(matches!(
            classify_at(
                plan,
                http::StatusCode::NOT_FOUND,
                Some("UnknownOperationException"),
                "unknown route",
                ACCOUNT,
                REGION,
            ),
            Err(ApiError::UnsupportedType(_))
        ));
    }
    Ok(())
}

#[tokio::test]
async fn given_retryable_sdk_response_when_request_is_retried_then_signed_bodies_match()
-> TestResult {
    use crate::sdk_test_support::{ReplayResponse, SdkReplay};
    use inventory_engine::limiter::{ApiExecutor, ExecutorConfig};

    let compiled = fixture::compile("firehose", "2015-08-04", &["ListDeliveryStreams"])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("firehose", "ListDeliveryStreams")
        .ok_or("Firehose plan absent")?;
    let mut headers = http::HeaderMap::new();
    headers.insert(
        http::header::CONTENT_TYPE,
        http::HeaderValue::from_static("application/x-amz-json-1.1"),
    );
    let mut replay = SdkReplay::new([
        ReplayResponse::new(
            http::StatusCode::SERVICE_UNAVAILABLE,
            headers.clone(),
            br#"{"message":"retry"}"#.as_slice(),
        ),
        ReplayResponse::new(http::StatusCode::OK, headers, br#"{}"#.as_slice()),
    ])
    .await?;
    let context = replay
        .context(REGION, "firehose", "ListDeliveryStreams")
        .await?;
    let account = inventory_core::inventory::AccountId::parse(ACCOUNT)?;
    let region = inventory_core::inventory::Region::Regional(
        inventory_core::inventory::RegionId::parse(REGION)?,
    );
    let input = crate::input::root_bindings(plan, Some(&account), Some(&region))?;
    let input = crate::sdk_test_support::value_from_record(&input)?;
    let executor = ApiExecutor::new(ExecutorConfig {
        max_attempts: 2,
        max_backoff_ms: 1,
        ..ExecutorConfig::default()
    })?;
    drop(
        executor
            .execute("firehose", || {
                let input = input.clone();
                async {
                    crate::sdk_test_support::invoke(
                        &context,
                        "firehose",
                        "ListDeliveryStreams",
                        input,
                    )
                    .await
                    .map_err(SdkServiceError::into_api_error)
                }
            })
            .await?,
    );
    let requests = replay.finish().await?;
    let [first, second] = requests.as_slice() else {
        return Err(format!("expected two SDK attempts, got {}", requests.len()).into());
    };
    assert_eq!(first.body, second.body);
    assert!(!second.headers.contains_key("x-amz-content-sha256"));
    Ok(())
}

#[tokio::test]
async fn given_apigatewayv2_json_tags_when_present_empty_or_populated_then_wire_presence_is_retained()
-> TestResult {
    use inventory_core::record::{FieldId, Key, Record, Value, ValueRef};

    // GetApi's reviewed binding references the source operation GetApis.
    let compiled = fixture::compile("apigatewayv2", "2018-11-29", &["GetApi", "GetApis"])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("apigatewayv2", "GetApi")
        .ok_or("GetApi plan absent")?;
    let input = Record::encode(&Value::Map(std::collections::BTreeMap::from([(
        Key::Field(FieldId::new(1313)?),
        Value::Text("a123".to_owned()),
    )])))?;
    for (body, expected) in [
        (
            r#"{"apiId":"a123","name":"example","protocolType":"HTTP"}"#,
            None,
        ),
        (
            r#"{"apiId":"a123","name":"example","protocolType":"HTTP","tags":{}}"#,
            Some(None),
        ),
        (
            r#"{"apiId":"a123","name":"example","protocolType":"HTTP","tags":{"Team":"ops"}}"#,
            Some(Some("ops")),
        ),
    ] {
        let (result, _) = crate::sdk_test_support::invoke_replay_result(
            plan,
            "us-east-1",
            &input,
            body.as_bytes().to_vec(),
        )
        .await?;
        let record = result?.record;
        let actual = match record.root().get_field(FieldId::new(27120)?)? {
            Some(ValueRef::Map(map)) => Some(match map.get_name("Team")? {
                Some(ValueRef::Text(value)) => Some(value),
                None => None,
                other => return Err(format!("unexpected Team tag value: {other:?}").into()),
            }),
            None => None,
            other => return Err(format!("unexpected tags value: {other:?}").into()),
        };
        assert_eq!(actual, expected);
    }
    Ok(())
}

#[tokio::test]
async fn given_cloudfront_http_payload_collection_when_empty_or_populated_then_payload_and_pagination_decode()
-> TestResult {
    use inventory_core::record::{FieldId, Record, Value, ValueRef};

    let compiled = fixture::compile("cloudfront", "2020-05-31", &["ListAnycastIpLists"])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("cloudfront", "ListAnycastIpLists")
        .ok_or("ListAnycastIpLists plan absent")?;
    for (body, expected_items, expected_marker) in [
        (
            r#"<AnycastIpListCollection xmlns="http://cloudfront.amazonaws.com/doc/2020-05-31/"><Marker></Marker><MaxItems>100</MaxItems><Quantity>0</Quantity><IsTruncated>false</IsTruncated></AnycastIpListCollection>"#,
            0,
            None,
        ),
        (
            r#"<AnycastIpListCollection xmlns="http://cloudfront.amazonaws.com/doc/2020-05-31/"><Marker></Marker><MaxItems>100</MaxItems><Quantity>1</Quantity><IsTruncated>true</IsTruncated><NextMarker>page2</NextMarker><Items><AnycastIpListSummary><Id>example-id</Id><Name>example</Name><Status>Deployed</Status><Arn>arn:aws:cloudfront::123456789012:anycast-ip-list/example-id</Arn><IpCount>21</IpCount><LastModifiedTime>2026-12-04T00:00:00Z</LastModifiedTime></AnycastIpListSummary></Items></AnycastIpListCollection>"#,
            1,
            Some("page2"),
        ),
    ] {
        let input = Record::encode(&Value::Map(std::collections::BTreeMap::new()))?;
        let (result, _) = crate::sdk_test_support::invoke_replay_result(
            plan,
            "us-east-1",
            &input,
            body.as_bytes().to_vec(),
        )
        .await?;
        let record = result?.record;
        let Some(ValueRef::Map(payload)) = record.root().get_field(FieldId::new(1291)?)? else {
            return Err("HTTP payload collection was absent".into());
        };
        let truncated = match payload.get_field(FieldId::new(13838)?)? {
            Some(ValueRef::Bool(value)) => value,
            other => return Err(format!("unexpected IsTruncated value: {other:?}").into()),
        };
        assert_eq!(truncated, expected_marker.is_some());
        let item_count = match payload.get_field(FieldId::new(13911)?)? {
            Some(ValueRef::List(items)) => items.count()?,
            None => 0,
            other => return Err(format!("unexpected payload Items value: {other:?}").into()),
        };
        assert_eq!(item_count, expected_items);
        let marker = match payload.get_field(FieldId::new(17452)?)? {
            Some(ValueRef::Text(value)) => Some(value),
            None => None,
            other => return Err(format!("unexpected NextMarker value: {other:?}").into()),
        };
        assert_eq!(marker, expected_marker);
    }
    Ok(())
}
