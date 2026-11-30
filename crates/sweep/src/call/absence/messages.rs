use aws_wire::response::{ResponseContext, errors};

enum Rule {
    GovCloud,
    Billing,
    FirewallManager,
    SecurityHub,
    Literal(&'static str),
}

impl Rule {
    fn matches(self, operation: &str, account: &str, region: &str, message: &str) -> bool {
        match self {
            Self::GovCloud => equals(
                message,
                &["No GovCloud account is linked to account ", account],
            ),
            Self::Billing => equals(
                message,
                &[
                    "Account ",
                    account,
                    " is not authorized to call ",
                    operation,
                    ". Only payer account is authorized",
                ],
            ),
            Self::FirewallManager => equals(
                message,
                &[
                    "No default admin could be found for account ",
                    account,
                    " in Region ",
                    region,
                ],
            ),
            Self::SecurityHub => equals(
                message,
                &[
                    "Account ",
                    account,
                    " is not subscribed to Security Hub CSPM in Region ",
                    region,
                ],
            ),
            Self::Literal(expected) => message == expected,
        }
    }
}

pub(super) fn confirms(
    service: &str,
    operation: &str,
    code: &str,
    context: ResponseContext<'_>,
    account: &str,
    region: &str,
) -> bool {
    let Some(rule) = rule(service, operation, code) else {
        return false;
    };
    matches!(errors::message(context), Ok(Some(message)) if rule.matches(operation, account, region, &message))
}

const SECURITY_LAKE_DISABLED: &str = "The request failed because Security Lake isn't enabled for your account in any Regions. Enable Security Lake for your account and then try again.";
const CACHE_GROUPS_UNAVAILABLE: &str =
    "Use of cache security groups is not permitted in this API version for your account.";
const CLUSTER_GROUPS_DISCONTINUED: &str = "Amazon Redshift has discontinued cluster security groups. For security group configuration, associate VPC security groups when creating or modifying your cluster.";

fn rule(service: &str, operation: &str, code: &str) -> Option<Rule> {
    match (service, operation, code) {
        ("account", "GetGovCloudAccountInformation", "ResourceNotFoundException") => {
            Some(Rule::GovCloud)
        }
        (
            "billingconductor",
            "ListBillingGroups" | "ListCustomLineItems" | "ListPricingPlans" | "ListPricingRules",
            "AccessDeniedException",
        ) => Some(Rule::Billing),
        (
            "fms",
            "GetNotificationChannel"
            | "ListAppsLists"
            | "ListPolicies"
            | "ListProtocolsLists"
            | "ListResourceSets",
            "AccessDeniedException",
        ) => Some(Rule::FirewallManager),
        (
            "macie2",
            "ListAllowLists" | "ListCustomDataIdentifiers" | "ListMembers" | "GetMacieSession",
            "AccessDeniedException",
        ) => Some(Rule::Literal("Macie is not enabled.")),
        ("macie2", "ListAllowLists", "ValidationException") => {
            Some(Rule::Literal("Macie is not enabled."))
        }
        (
            "securityhub",
            "DescribeActionTargets"
            | "DescribeHub"
            | "GetEnabledStandards"
            | "ListAutomationRules"
            | "ListFindingAggregators"
            | "ListMembers",
            "InvalidAccessException",
        ) => Some(Rule::SecurityHub),
        (
            "securityhub",
            "ListConnectorsV2" | "ListAggregatorsV2" | "ListAutomationRulesV2",
            "ConflictException",
        ) => Some(Rule::Literal(
            "Security Hub V2 is not enabled for the account",
        )),
        ("securityhub", "ListFreeTrialStatusesV2", "ValidationException") => {
            Some(Rule::Literal("Organization not found"))
        }
        ("snow-device-management", "ListDevices", "AccessDeniedException") => {
            Some(Rule::Literal("No devices found in this region."))
        }
        ("securitylake", "ListSubscribers", "ResourceNotFoundException") => {
            Some(Rule::Literal(SECURITY_LAKE_DISABLED))
        }
        ("elasticache", "DescribeCacheSecurityGroups", "InvalidParameterValue") => {
            Some(Rule::Literal(CACHE_GROUPS_UNAVAILABLE))
        }
        ("redshift", "DescribeClusterSecurityGroups", "InvalidParameterValue") => {
            Some(Rule::Literal(CLUSTER_GROUPS_DISCONTINUED))
        }
        // Reserved Instances Listings not opted in
        ("ec2", "DescribeReservedInstancesListings", "OptInRequired") => Some(Rule::Literal(
            "You are not authorized to use the requested product",
        )),
        // Control Tower not set up
        ("controltower", "ListEnabledControls", "ResourceNotFoundException") => {
            Some(Rule::Literal("you must create a landing zone first"))
        }
        ("controltower", "ListEnabledBaselines", "ValidationException") => Some(Rule::Literal(
            "could not assume the 'AWSControlTowerAdmin' role",
        )),
        // Direct Connect not authorized
        ("direct-connect", "DescribeInterconnects", "DirectConnectClientException") => {
            Some(Rule::Literal("is not an authorized Direct Connect partner"))
        }
        // ObservabilityAdmin not enabled
        (
            "observabilityadmin",
            "ListTelemetryRules" | "ListTelemetryRulesForOrganization",
            "ValidationException",
        ) => Some(Rule::Literal("Telemetry evaluation is not enabled")),
        // License Manager Linux Subscriptions not onboarded
        (
            "license-manager-linux-subscriptions",
            "ListRegisteredSubscriptionProviders"
            | "ListLinuxSubscriptions"
            | "ListLinuxSubscriptionInstances",
            "ValidationException",
        ) => Some(Rule::Literal(
            "Account needs to be onboarded to Linux subscriptions",
        )),
        // SSM Contacts not set up
        ("ssm-contacts", "ListRotations", "ValidationException") => {
            Some(Rule::Literal("Account not found for the request"))
        }
        // QuickSight not subscribed
        ("quicksight", "ListOAuthClientApplications", "ResourceNotFoundException") => {
            Some(Rule::Literal("is not subscribed to QuickSight"))
        }
        ("quicksight", "ListNamespaces", "ResourceNotFoundException") => {
            Some(Rule::Literal("Account information for account"))
        }
        ("quicksight", "ListVPCConnections", "ResourceNotFoundException") => {
            Some(Rule::Literal("Account information for account"))
        }
        ("quicksight", "ListCustomPermissions", "ResourceNotFoundException") => {
            Some(Rule::Literal("Namespace default not found in account"))
        }
        // Redshift Serverless not set up
        ("redshift-serverless", "ListTableRestoreStatus", "ResourceNotFoundException") => {
            Some(Rule::Literal("Workgroup and namespace not found"))
        }
        // EFS no replications found
        ("efs", "DescribeReplicationConfigurations", "ReplicationNotFound") => {
            Some(Rule::Literal("No replications found"))
        }
        // SESv2 sandbox mode
        ("sesv2", "ListImportJobs", "BadRequestException") => {
            Some(Rule::Literal("Your account is still in the sandbox"))
        }
        // Snowball ListClusters not available
        ("snowball", "ListClusters", "ValidationException") => Some(Rule::Literal(
            "The ListClusters operation is not available for this account",
        )),
        _ => None,
    }
}

fn equals(message: &str, expected: &[&str]) -> bool {
    expected
        .iter()
        .try_fold(message, |rest, part| rest.strip_prefix(*part))
        == Some("")
}
