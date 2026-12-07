use super::*;

#[tokio::test]
async fn given_real_macie_error_responses_when_classified_then_only_disabled_macie_is_absent()
-> TestResult {
    use crate::sdk_test_support::{ReplayResponse, SdkReplay};
    use inventory_engine::limiter::ApiError;

    let operation = "ListCustomDataIdentifiers";
    let compiled = fixture::compile("macie2", "2020-01-01", &[operation])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("macie2", operation)
        .ok_or("Macie plan missing")?;
    for (provider_message, absent) in [("Macie is not enabled.", true), ("Access denied.", false)] {
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-amzn-errortype",
            http::HeaderValue::from_static("AccessDeniedException"),
        );
        let body = serde_json::to_vec(&serde_json::json!({"message": provider_message}))?;
        let replay =
            SdkReplay::new([ReplayResponse::new(StatusCode::FORBIDDEN, headers, body)]).await?;
        let context = replay.context(REGION, "macie2", operation).await?;
        let error = crate::sdk_test_support::invoke(
            &context,
            "macie2",
            operation,
            inventory_core::record::Value::Map(Default::default()),
        )
        .await
        .err()
        .ok_or("SDK accepted forbidden response")?;
        let reason = format!(
            "AWS service failure: AccessDenied (AccessDeniedException): {provider_message}"
        );
        match validate_status(plan, error) {
            Ok(response) if absent => assert!(
                matches!(response.decode(), Err(SweepError::Absent(message)) if message == reason)
            ),
            Err(ApiError::Denied(message)) if !absent => assert_eq!(message, reason),
            _ => return Err(format!("wrong scope outcome for {provider_message}").into()),
        }
    }
    Ok(())
}

#[test]
fn recorded_unconfigured_services_do_not_mask_other_errors() {
    for (service, operation, code, message, expected) in [
        (
            "securityhub",
            "ListConnectorsV2",
            "ConflictException",
            "Security Hub V2 is not enabled for 000000000000",
            Verdict::Absent,
        ),
        (
            "observabilityadmin",
            "ListTelemetryRules",
            "ValidationException",
            "Telemetry evaluation is not enabled for the requester account",
            Verdict::Absent,
        ),
        (
            "observabilityadmin",
            "ListTelemetryRulesForOrganization",
            "ValidationException",
            "Telemetry evaluation is not enabled for the organization",
            Verdict::Absent,
        ),
        (
            "ec2",
            "DescribeReservedInstancesListings",
            "OptInRequired",
            " AccountId '000000000000', You are not authorized to use the requested product. Please complete the seller registration null.",
            Verdict::Absent,
        ),
        (
            "controltower",
            "ListEnabledControls",
            "ResourceNotFoundException",
            "AWS Control Tower cannot complete the operation, because you must create a landing zone first. To continue, create your landing zone from the console, or call the CreateLandingZone API.",
            Verdict::Absent,
        ),
        (
            "direct-connect",
            "DescribeInterconnects",
            "DirectConnectClientException",
            "Account 000000000000 is not an authorized Direct Connect partner in us-east-1.",
            Verdict::Absent,
        ),
        (
            "license-manager-linux-subscriptions",
            "ListLinuxSubscriptions",
            "ValidationException",
            "Account needs to be onboarded to Linux subscriptions. Either the onboarding has not been requested or Linux subscriptions discovery is disabled.",
            Verdict::Absent,
        ),
        (
            "ssm-contacts",
            "ListRotations",
            "ValidationException",
            "Invalid value provided - Account not found for the request",
            Verdict::Absent,
        ),
        (
            "quicksight",
            "ListOAuthClientApplications",
            "ResourceNotFoundException",
            "Account 000000000000 is not subscribed to QuickSight",
            Verdict::Absent,
        ),
        (
            "quicksight",
            "ListNamespaces",
            "ResourceNotFoundException",
            "Account settings not found ",
            Verdict::Absent,
        ),
        (
            "quicksight",
            "ListVPCConnections",
            "ResourceNotFoundException",
            "Account information for account 000000000000 is not found.",
            Verdict::Absent,
        ),
        (
            "quicksight",
            "ListCustomPermissions",
            "ResourceNotFoundException",
            "Namespace default not found in account 000000000000. AWS account ID: 000000000000, Namespace: default.",
            Verdict::Absent,
        ),
        (
            "redshift-serverless",
            "ListTableRestoreStatus",
            "ResourceNotFoundException",
            "Workgroup and namespace not found. Set up resources with the create-namespace and create-workgroups operations.",
            Verdict::Absent,
        ),
        (
            "efs",
            "DescribeReplicationConfigurations",
            "ReplicationNotFound",
            "No replications found.",
            Verdict::Absent,
        ),
        (
            "sesv2",
            "ListImportJobs",
            "BadRequestException",
            "Your account is still in the sandbox.",
            Verdict::Absent,
        ),
        (
            "snowball",
            "ListClusters",
            "ValidationException",
            "The ListClusters operation is not available for this account.",
            Verdict::Unsupported,
        ),
        (
            "iotsitewise",
            "ListDatasets",
            "InvalidRequestException",
            "Feature not supported yet.",
            Verdict::Unsupported,
        ),
        (
            "guardduty",
            "ListCustomDetectionRules",
            "BadRequestException",
            "The request is rejected because no detector was found for your account.",
            Verdict::Absent,
        ),
        (
            "guardduty",
            "ListCustomDetectionRuleAssociations",
            "BadRequestException",
            "The request is rejected because no detector was found for your account.",
            Verdict::Absent,
        ),
        (
            "iot",
            "DescribeDefaultAuthorizer",
            "ResourceNotFoundException",
            "Default authorizer not found",
            Verdict::Absent,
        ),
        (
            "route53resolver",
            "ListTagsForResource",
            "InvalidRequestException",
            "[RSLVR-00903] Cannot tag Auto Defined Rule.",
            Verdict::Unsupported,
        ),
        (
            "ec2",
            "DescribeTrunkInterfaceAssociations",
            "OperationNotPermitted",
            "User 000000000000 is not permitted to perform this operation",
            Verdict::Denied,
        ),
        (
            "transcribe",
            "ListMedicalScribeJobs",
            "BadRequestException",
            "Your account isn't authorized to call this operation. Check your account permissions and try your request again.",
            Verdict::Denied,
        ),
        (
            "bedrock",
            "ListPromptRouters",
            "ValidationException",
            "You don't have the permissions to perform the requested operation.",
            Verdict::Denied,
        ),
        (
            "bedrock",
            "ListPromptRouters",
            "ValidationException",
            "The requested operation is not recognized by the service.",
            Verdict::Unsupported,
        ),
        (
            "controltower",
            "ListEnabledBaselines",
            "ValidationException",
            "AWS Control Tower could not complete the operation because it could not assume the 'AWSControlTowerAdmin' role. Check the configuration for this role and try again.",
            Verdict::Prerequisite,
        ),
        (
            "odb",
            "ListOdbNetworks",
            "AccessDeniedException",
            "Can't process the request because the account isn't onboarded to the service. To access Oracle Database@AWS, either subscribe to an offer through AWS Marketplace or request access from an existing subscriber.",
            Verdict::Prerequisite,
        ),
        (
            "license-manager",
            "ListLicenses",
            "AccessDeniedException",
            "Service role not found. Consult setup procedures in License Manager User Guide and create the required role for the service.",
            Verdict::Prerequisite,
        ),
        (
            "license-manager-user-subscriptions",
            "ListInstances",
            "AccessDeniedException",
            "Service Linked role is not present",
            Verdict::Prerequisite,
        ),
        (
            "inspector2",
            "ListCisScanConfigurations",
            "AccessDeniedException",
            "Invoking account is not enabled.",
            Verdict::Prerequisite,
        ),
        (
            "securityhub",
            "ListExportJobsV2",
            "AccessDeniedException",
            "Security Hub V2 is not enabled for 000000000000",
            Verdict::Prerequisite,
        ),
        (
            "snow-device-management",
            "ListDevices",
            "AccessDeniedException",
            "No devices found in this region.",
            Verdict::Absent,
        ),
        (
            "snow-device-management",
            "ListTasks",
            "AccessDeniedException",
            "No devices found in this region.",
            Verdict::Prerequisite,
        ),
        (
            "iot",
            "ListCustomMetrics",
            "UnauthorizedException",
            "This feature is no longer available to new customers. For more information, see https://docs.aws.amazon.com/iot-device-defender/latest/devguide/dd-detect-availability-change.html",
            Verdict::Prerequisite,
        ),
        (
            "workspaces",
            "DescribeWorkspacesPools",
            "AccessDeniedException",
            "Amazon WorkSpaces Pools is no longer available to new customers as of 7/30/2026. Refer to https://docs.aws.amazon.com/workspaces/latest/adminguide/wsp-pools-end-of-support.html",
            Verdict::Prerequisite,
        ),
        (
            "machine-learning",
            "DescribeMLModels",
            "AccessDeniedException",
            "Thank you for your interest in Amazon Machine Learning. AmazonML is no longer available to new customers.  Please consider using Amazon SageMaker.",
            Verdict::Prerequisite,
        ),
        (
            "macie2",
            "ListClassificationScopes",
            "AccessDeniedException",
            "Account Id: [000000000000] has not been onboarded",
            Verdict::Absent,
        ),
        (
            "macie2",
            "ListAllowLists",
            "AccessDeniedException",
            "The request failed because Macie isn’t enabled in the specified AWS Region.",
            Verdict::Absent,
        ),
        (
            "macie2",
            "ListFindingsFilters",
            "AccessDeniedException",
            "Macie is not enabled.",
            Verdict::Absent,
        ),
        (
            "macie2",
            "ListMembers",
            "AccessDeniedException",
            "Macie is not enabled",
            Verdict::Absent,
        ),
        (
            "securityhub",
            "ListFreeTrialStatusesV2",
            "ValidationException",
            "Organization not found: 'o-abcdefghij'.",
            Verdict::Denied,
        ),
        (
            "securityhub",
            "ListMembers",
            "BadRequestException",
            "The request is rejected since no such resource found.",
            Verdict::Denied,
        ),
        (
            "securityhub",
            "ListInvitations",
            "BadRequestException",
            "The request is rejected since no such resource found.",
            Verdict::Denied,
        ),
        (
            "account",
            "GetGovCloudAccountInformation",
            "GovCloudAccountDoesNotExist",
            "GovCloud Account ID not found for Standard Account - 000000000000.",
            Verdict::Absent,
        ),
    ] {
        assert_eq!(
            messages::verdict(service, operation, code, message, ACCOUNT, REGION),
            Some(expected),
            "{service}:{operation}"
        );
        assert_eq!(
            messages::verdict(
                service,
                operation,
                code,
                "invalid resource selector",
                ACCOUNT,
                REGION
            ),
            None
        );
        if message.contains(ACCOUNT) {
            assert_eq!(
                messages::verdict(service, operation, code, message, "111111111111", REGION),
                None
            );
        }
    }
}

#[test]
fn missing_user_keyspaces_table_stays_a_failure() {
    let error = service_error(
        StatusCode::NOT_FOUND,
        Some("ResourceNotFoundException"),
        "Table application.missing does not exist",
    );
    assert_eq!(
        verdict(
            "keyspaces",
            "GetTable",
            "ResourceNotFoundException",
            &error,
            ACCOUNT,
            REGION
        ),
        None
    );
}

#[test]
fn near_miss_provider_messages_do_not_match_new_outcome_rules() {
    for (service, operation, code, message) in [
        (
            "ec2",
            "DescribeTrunkInterfaceAssociations",
            "OperationNotPermitted",
            "User 111111111111 is not permitted to perform this operation",
        ),
        (
            "ec2",
            "DescribeTrunkInterfaceAssociations",
            "OperationNotPermitted",
            "User 000000000000 is not permitted to perform this operation.",
        ),
        (
            "transcribe",
            "ListMedicalScribeJobs",
            "BadRequestException",
            "Access denied.",
        ),
        (
            "bedrock",
            "ListPromptRouters",
            "ValidationException",
            "The requested operation is not recognized by the service",
        ),
        (
            "macie2",
            "ListClassificationJobs",
            "AccessDeniedException",
            "Macie is suspended.",
        ),
        (
            "iot",
            "ListThings",
            "UnauthorizedException",
            "This feature is no longer available to new customers. For more information, see https://docs.aws.amazon.com/iot-device-defender/latest/devguide/dd-detect-availability-change.html",
        ),
        (
            "controltower",
            "ListEnabledBaselines",
            "ValidationException",
            "AWS Control Tower could not complete the operation because it could not assume the 'AWSControlTowerReadOnlyRole' role.",
        ),
        (
            "securityhub",
            "ListFreeTrialStatusesV2",
            "ValidationException",
            "Organization not found: 'o-'.",
        ),
        (
            "securityhub",
            "ListFreeTrialStatusesV2",
            "ValidationException",
            "Organization not found: 'O-ytp452cksy'.",
        ),
        (
            "securityhub",
            "ListFreeTrialStatusesV2",
            "ValidationException",
            "Organization not found: 'ytp452cksy'.",
        ),
        (
            "account",
            "GetGovCloudAccountInformation",
            "GovCloudAccountDoesNotExist",
            "GovCloud Account ID not found for Standard Account - 111111111111.",
        ),
        (
            "quicksight",
            "ListNamespaces",
            "ResourceNotFoundException",
            "Account settings not found in this region",
        ),
    ] {
        assert_eq!(
            messages::verdict(service, operation, code, message, ACCOUNT, REGION),
            None,
            "{service}:{operation} {message}"
        );
    }
}
