use super::*;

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
            "Account settings not found",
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
