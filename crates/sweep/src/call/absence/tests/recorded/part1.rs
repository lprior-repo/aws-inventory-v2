use super::*;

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
