use super::Verdict;

enum Rule {
    GovCloud,
    Billing,
    FirewallManager,
    SecurityHub,
    AccountMessage(&'static str),
    ScopedAccount(&'static str, &'static str),
    QuickSightDefaultNamespace,
    DirectConnectPartner,
    ReservedInstanceSeller,
    QuickSightSubscription,
    OperationNotSupported,
    OperationNotAllowlisted,
    Literal(&'static str),
    Prefix(&'static str),
    Any(&'static [&'static str]),
    OrganizationNotFound,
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
            Self::SecurityHub => {
                equals(
                    message,
                    &[
                        "Account ",
                        account,
                        " is not subscribed to Security Hub CSPM in Region ",
                        region,
                    ],
                ) || equals(message, &["Account ", account, SECURITY_HUB_CSPM_DISABLED])
            }
            Self::AccountMessage(suffix) => equals(message, &["Account ", account, suffix]),
            Self::ScopedAccount(prefix, suffix) => equals(message, &[prefix, account, suffix]),
            Self::QuickSightDefaultNamespace => equals(
                message,
                &[
                    "Namespace default not found in account ",
                    account,
                    ". AWS account ID: ",
                    account,
                    ", Namespace: default.",
                ],
            ),
            Self::DirectConnectPartner => equals(
                message,
                &[
                    "Account ",
                    account,
                    " is not an authorized Direct Connect partner in ",
                    region,
                    ".",
                ],
            ),
            Self::ReservedInstanceSeller => equals(
                message.trim_start(),
                &[
                    "AccountId '",
                    account,
                    "', You are not authorized to use the requested product. Please complete the seller registration null.",
                ],
            ),
            Self::QuickSightSubscription => equals(
                message,
                &[
                    "Account: ",
                    account,
                    " does not have QuickSight subscription.",
                ],
            ),
            Self::OperationNotSupported => equals(
                message,
                &["The operation ", operation, " is not supported."],
            ),
            Self::OperationNotAllowlisted => equals(
                message,
                &["This account is not allow listed to call ", operation],
            ),
            Self::Literal(expected) => message == expected,
            Self::Prefix(expected) => message.starts_with(expected),
            Self::Any(expected) => expected.contains(&message),
            Self::OrganizationNotFound => message
                .strip_prefix("Organization not found: 'o-")
                .and_then(|rest| rest.strip_suffix("'."))
                .is_some_and(|id| {
                    !id.is_empty()
                        && id
                            .bytes()
                            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
                }),
        }
    }
}

pub(super) fn verdict(
    service: &str,
    operation: &str,
    code: &str,
    message: &str,
    account: &str,
    region: &str,
) -> Option<Verdict> {
    if (service, operation, code, message)
        == (
            "bedrock",
            "ListPromptRouters",
            "ValidationException",
            BEDROCK_NOT_PERMITTED,
        )
    {
        return Some(Verdict::Denied);
    }
    let (verdict, rule) = rule(service, operation, code)?;
    rule.matches(operation, account, region, message)
        .then_some(verdict)
}

const SECURITY_LAKE_DISABLED: &str = "The request failed because Security Lake isn't enabled for your account in any Regions. Enable Security Lake for your account and then try again.";
const CACHE_GROUPS_UNAVAILABLE: &str =
    "Use of cache security groups is not permitted in this API version for your account.";
const CLUSTER_GROUPS_DISCONTINUED: &str = "Amazon Redshift has discontinued cluster security groups. For security group configuration, associate VPC security groups when creating or modifying your cluster.";
const CALL_ANALYTICS_UNSUPPORTED: &str = "Call Analytics isn't supported in this region. Check the region that you're using and try your request again.";
const TRANSCRIBE_NOT_AUTHORIZED: &str = "Your account isn't authorized to call this operation. Check your account permissions and try your request again.";
const BEDROCK_NOT_PERMITTED: &str =
    "You don't have the permissions to perform the requested operation.";
const UNKNOWN_OPERATION: &[&str] = &["Unknown Operation", "Unknown operation"];
const CONTROL_TOWER_ADMIN_ROLE_MISSING: &[&str] = &[
    "AWS Control Tower could not complete the operation because it could not assume the 'AWSControlTowerAdmin' role.",
    "AWS Control Tower could not complete the operation because it could not assume the 'AWSControlTowerAdmin' role. Check the configuration for this role and try again.",
];
const BEDROCK_NOT_RECOGNIZED: &str = "The requested operation is not recognized by the service.";
const CODEGURU_SECURITY_RETIRED: &str = "Amazon CodeGuru Security is no longer supported.";
const VPCE_NOT_ALLOWLISTED: &str = "Account not allowlisted for VPCE usage";
const GLOBAL_TABLE_NOT_FOUND: &str = "Global table with name:";
const DOCDB_ENGINE_UNRECOGNIZED: &str = "Unrecognized engine name: docdb";
const SECURITY_HUB_CSPM_DISABLED: &str = " is not subscribed to AWS Security Hub CSPM";

fn rule(service: &str, operation: &str, code: &str) -> Option<(Verdict, Rule)> {
    use Verdict::{Absent, Denied, Prerequisite, Unsupported};
    match (service, operation, code) {
        ("account", "GetGovCloudAccountInformation", "ResourceNotFoundException") => {
            Some((Absent, Rule::GovCloud))
        }
        ("account", "GetGovCloudAccountInformation", "GovCloudAccountDoesNotExist") => Some((
            Absent,
            Rule::ScopedAccount("GovCloud Account ID not found for Standard Account - ", "."),
        )),
        (
            "billingconductor",
            "ListBillingGroups" | "ListCustomLineItems" | "ListPricingPlans" | "ListPricingRules",
            "AccessDeniedException",
        ) => Some((Absent, Rule::Billing)),
        (
            "fms",
            "GetNotificationChannel"
            | "ListAppsLists"
            | "ListPolicies"
            | "ListProtocolsLists"
            | "ListResourceSets",
            "AccessDeniedException",
        ) => Some((Absent, Rule::FirewallManager)),
        // Disabling Macie deletes its regional resources; suspension is distinct.
        // https://docs.aws.amazon.com/macie/latest/user/disable-macie.html
        (
            "macie2",
            "ListAllowLists"
            | "ListClassificationJobs"
            | "ListCustomDataIdentifiers"
            | "ListFindingsFilters"
            | "ListMembers"
            | "ListSensitivityInspectionTemplates"
            | "GetMacieSession",
            "AccessDeniedException",
        ) => Some((
            Absent,
            Rule::Any(&[
                "Macie is not enabled.",
                "Macie is not enabled",
                "The request failed because Macie isn’t enabled in the specified AWS Region.",
            ]),
        )),
        ("macie2", "ListClassificationScopes", "AccessDeniedException") => Some((
            Absent,
            Rule::ScopedAccount("Account Id: [", "] has not been onboarded"),
        )),
        ("macie2", "ListAllowLists", "ValidationException") => {
            Some((Absent, Rule::Literal("Macie is not enabled.")))
        }
        (
            "securityhub",
            "DescribeActionTargets"
            | "DescribeHub"
            | "GetEnabledStandards"
            | "GetInsights"
            | "ListAutomationRules"
            | "ListEnabledProductsForImport"
            | "ListFindingAggregators"
            | "ListMembers",
            "InvalidAccessException",
        ) => Some((Absent, Rule::SecurityHub)),
        ("securityhub", "ListMembers" | "ListInvitations", "BadRequestException") => Some((
            Denied,
            Rule::Literal("The request is rejected since no such resource found."),
        )),
        ("securityhub", "ListConnectors", "InvalidAccessException") => Some((
            Absent,
            Rule::AccountMessage(" is not subscribed to AWS Security Hub"),
        )),
        (
            "quicksight",
            "ListAnalyses" | "ListDashboards" | "ListFolders" | "ListTemplates" | "ListThemes",
            "UnsupportedUserEditionException",
        ) => Some((
            Absent,
            Rule::AccountMessage(" is not subscribed for QuickSight"),
        )),
        (
            "securityhub",
            "ListConnectorsV2" | "ListAggregatorsV2" | "ListAutomationRulesV2",
            "ConflictException",
        ) => Some((
            Absent,
            Rule::ScopedAccount("Security Hub V2 is not enabled for ", ""),
        )),
        ("securityhub", "ListFreeTrialStatusesV2", "ValidationException") => {
            Some((Denied, Rule::OrganizationNotFound))
        }
        ("snow-device-management", "ListDevices", "AccessDeniedException") => {
            Some((Absent, Rule::Literal("No devices found in this region.")))
        }
        ("snow-device-management", "ListTasks", "AccessDeniedException") => Some((
            Prerequisite,
            Rule::Literal("No devices found in this region."),
        )),
        (
            "iot",
            "ListCustomMetrics" | "ListDimensions" | "ListSecurityProfiles",
            "UnauthorizedException",
        ) => Some((
            Prerequisite,
            Rule::Literal(
                "This feature is no longer available to new customers. For more information, see https://docs.aws.amazon.com/iot-device-defender/latest/devguide/dd-detect-availability-change.html",
            ),
        )),
        ("workspaces", "DescribeWorkspacesPools", "AccessDeniedException") => Some((
            Prerequisite,
            Rule::Literal(
                "Amazon WorkSpaces Pools is no longer available to new customers as of 7/30/2026. Refer to https://docs.aws.amazon.com/workspaces/latest/adminguide/wsp-pools-end-of-support.html",
            ),
        )),
        (
            "machine-learning",
            "DescribeBatchPredictions" | "DescribeEvaluations" | "DescribeMLModels",
            "AccessDeniedException",
        ) => Some((
            Prerequisite,
            Rule::Literal(
                "Thank you for your interest in Amazon Machine Learning. AmazonML is no longer available to new customers.  Please consider using Amazon SageMaker.",
            ),
        )),
        ("timestream-write", "ListBatchLoadTasks" | "ListDatabases", "AccessDeniedException")
        | ("timestream-query", "ListScheduledQueries", "AccessDeniedException") => Some((
            Prerequisite,
            Rule::Literal(
                "Only existing Timestream for LiveAnalytics customers can access the service. Reach out to AWS support, for more information.",
            ),
        )),
        ("quicksight", "ListTopics" | "ListTopicsV2", "AccessDeniedException") => Some((
            Prerequisite,
            Rule::Literal("Could not find namespace for account"),
        )),
        ("quicksight", "ListAgents", "AccessDeniedException") => Some((
            Prerequisite,
            Rule::ScopedAccount(
                "Service access is disabled for account ",
                " based on feature flag agents_service_access",
            ),
        )),
        ("quicksight", "ListDlpSettings", "AccessDeniedException") => Some((
            Prerequisite,
            Rule::Literal("Operation not enabled for this account"),
        )),
        ("cloudsearch", "DescribeDomains", "NotAuthorized") => Some((
            Prerequisite,
            Rule::Literal(
                "New domain creation not supported on this account. Please reach out to AWS Support for assistance.",
            ),
        )),
        (
            "textract",
            "ListAdapterVersions" | "ListAdapters" | "ListProjects",
            "AccessDeniedException",
        ) => Some((Prerequisite, Rule::OperationNotAllowlisted)),
        ("translate", "ListParallelData", "NotAuthorizedException") => Some((
            Prerequisite,
            Rule::Literal(
                "Your account has been block-listed for access to Amazon Translate. Please contact AWS Support: https://aws.amazon.com/contact-us/",
            ),
        )),
        (
            "chime-sdk-media-pipelines",
            "ListMediaInsightsPipelineConfigurations",
            "ForbiddenException",
        ) => Some((Prerequisite, Rule::Literal("AWS account is not enabled"))),
        ("iot-managed-integrations", "ListOtaTasks", "AccessDeniedException") => Some((
            Prerequisite,
            Rule::Literal("Please register the custom endpoint and onboard the managed thing"),
        )),
        (
            "partnercentral-selling",
            "ListEngagements" | "ListSolutions",
            "AccessDeniedException",
        ) => Some((
            Prerequisite,
            Rule::Literal(
                "This action requires an active AWS Partner benefit. Register as an AWS Partner if you haven't already, or contact AWS Partner Central Support.",
            ),
        )),
        ("migrationhuborchestrator", "ListWorkflows", "AccessDeniedException") => Some((
            Prerequisite,
            Rule::Literal(
                "AWS Migration Hub is no longer open to new customers starting November 7, 2025. For capabilities similar to AWS Migration Hub explore AWS Transform (https://aws.amazon.com/transform/).",
            ),
        )),
        ("securityhub", "ListConfigurationPolicies", "AccessDeniedException") => Some((
            Prerequisite,
            Rule::Literal(
                "Must be a Security Hub delegated administrator with Central Configuration enabled",
            ),
        )),
        ("s3-control", "ListStorageLensGroups", "AccessDenied") => Some((
            Unsupported,
            Rule::Literal("This Region isn't a supported home Region for S3 Storage Lens groups."),
        )),
        (
            "pinpoint-email",
            "ListConfigurationSets" | "ListDedicatedIpPools" | "ListEmailIdentities",
            "AccessDeniedException",
        ) => Some((
            Unsupported,
            Rule::Literal(
                "On October 30, 2026, AWS will end support for Amazon Pinpoint Email, for email sending please use the Amazon Simple Email v2 APIs: https://docs.aws.amazon.com/ses/latest/APIReference-V2",
            ),
        )),
        ("securitylake", "ListSubscribers", "ResourceNotFoundException") => {
            Some((Absent, Rule::Literal(SECURITY_LAKE_DISABLED)))
        }
        ("elasticache", "DescribeCacheSecurityGroups", "InvalidParameterValue") => {
            Some((Absent, Rule::Literal(CACHE_GROUPS_UNAVAILABLE)))
        }
        ("redshift", "DescribeClusterSecurityGroups", "InvalidParameterValue") => {
            Some((Absent, Rule::Literal(CLUSTER_GROUPS_DISCONTINUED)))
        }
        ("quicksight", "ListSpaces" | "ListAgents", "PreconditionNotMetException") => {
            Some((Absent, Rule::QuickSightSubscription))
        }
        ("quicksight", "ListApprovalPolicies", "AccessDeniedException") => Some((
            Absent,
            Rule::Prefix("Governance approval workflows is not enabled for this account"),
        )),
        ("fsx", "DescribeFileCaches", "BadRequest") => Some((
            Absent,
            Rule::Literal("The requested feature is not enabled for this AWS account."),
        )),
        ("shield", "ListProtections" | "ListProtectionGroups", "ResourceNotFoundException") => {
            Some((Absent, Rule::Literal("The subscription does not exist.")))
        }
        (
            "odb",
            "ListAutonomousDatabases"
            | "ListCloudAutonomousVmClusters"
            | "ListCloudExadataInfrastructures"
            | "ListCloudVmClusters"
            | "ListExadbVmClusters"
            | "ListExascaleDbStorageVaults"
            | "ListOdbNetworks"
            | "ListOdbPeeringConnections",
            "AccessDeniedException",
        ) => Some((
            Prerequisite,
            Rule::Prefix(
                "Can't process the request because the account isn't onboarded to the service.",
            ),
        )),
        (
            "auditmanager",
            "ListAssessmentFrameworks"
            | "ListAssessmentReports"
            | "ListAssessments"
            | "ListControls",
            "AccessDeniedException",
        ) => Some((
            Prerequisite,
            Rule::Literal(
                "Please complete AWS Audit Manager setup from home page to enable this action in this account.",
            ),
        )),
        (
            "license-manager",
            "ListLicenseAssetGroups"
            | "ListLicenseConfigurations"
            | "ListLicenseManagerReportGenerators"
            | "ListLicenses",
            "AccessDeniedException",
        ) => Some((
            Prerequisite,
            Rule::Literal(
                "Service role not found. Consult setup procedures in License Manager User Guide and create the required role for the service.",
            ),
        )),
        (
            "license-manager-user-subscriptions",
            "ListIdentityProviders" | "ListInstances" | "ListLicenseServerEndpoints",
            "AccessDeniedException",
        ) => Some((
            Prerequisite,
            Rule::Literal("Service Linked role is not present"),
        )),
        ("inspector2", "ListCisScanConfigurations", "AccessDeniedException") => Some((
            Prerequisite,
            Rule::Literal("Invoking account is not enabled."),
        )),
        ("securityhub", "ListExportJobsV2", "AccessDeniedException") => Some((
            Prerequisite,
            Rule::ScopedAccount("Security Hub V2 is not enabled for ", ""),
        )),
        ("odb", "ListAutonomousDatabases", "ValidationException") => Some((
            Unsupported,
            Rule::Prefix(
                "Oracle Database@AWS doesn't support Autonomous Database in the current Region.",
            ),
        )),
        ("notifications", "ListManagedNotificationConfigurations", "ValidationException") => {
            Some((
                Unsupported,
                Rule::Prefix(
                    "API ListManagedNotificationConfigurationsActivity is not available in ",
                ),
            ))
        }
        ("iotsitewise", "ListWorkspaces", "InvalidRequestException") => Some((
            Unsupported,
            Rule::Literal("This feature is not supported yet"),
        )),
        (
            "guardduty",
            "ListCustomDetectionRules" | "ListCustomDetectionRuleAssociations",
            "BadRequestException",
        ) => Some((
            Absent,
            Rule::Literal(
                "The request is rejected because no detector was found for your account.",
            ),
        )),
        ("iot", "DescribeDefaultAuthorizer", "ResourceNotFoundException") => {
            Some((Absent, Rule::Literal("Default authorizer not found")))
        }
        ("route53resolver", "ListTagsForResource", "InvalidRequestException") => Some((
            Unsupported,
            Rule::Literal("[RSLVR-00903] Cannot tag Auto Defined Rule."),
        )),
        ("iotsitewise", "ListDatasets" | "ListComputationModels", "InvalidRequestException") => {
            Some((Unsupported, Rule::Literal("Feature not supported yet.")))
        }
        ("chime-sdk-voice", "ListPhoneNumbers", "BadRequestException") => Some((
            Unsupported,
            Rule::Literal("The operation is not supported in this AWS Region"),
        )),
        ("chime-sdk-voice", "ListVoiceConnectorGroups", "ForbiddenException") => {
            Some((Unsupported, Rule::Literal("Request is not permitted")))
        }
        ("gamelift", "ListContainerFleets", "UnsupportedRegionException") => Some((
            Unsupported,
            Rule::Literal("This region does not support GameLift Containers."),
        )),
        ("gamelift", "DescribeMatchmakingRuleSets", "UnsupportedRegionException") => {
            Some((Unsupported, Rule::Literal("This region is not supported.")))
        }
        (
            "transcribe",
            "ListCallAnalyticsJobs" | "ListCallAnalyticsCategories",
            "BadRequestException",
        ) => Some((Unsupported, Rule::Literal(CALL_ANALYTICS_UNSUPPORTED))),
        ("transcribe", "ListLanguageModels" | "ListMedicalScribeJobs", "BadRequestException") => {
            Some((Denied, Rule::Literal(TRANSCRIBE_NOT_AUTHORIZED)))
        }
        ("memorydb", "DescribeMultiRegionClusters", "InvalidParameterValueException") => Some((
            Unsupported,
            Rule::Literal("This API operation is currently unavailable."),
        )),
        ("medialive", "ListClusters" | "ListNetworks", "NotFoundException") => Some((
            Unsupported,
            Rule::Literal("Unable to determine service/operation name to be authorized"),
        )),
        (
            "bedrock",
            "ListCustomModels"
            | "ListCustomModelDeployments"
            | "ListModelCopyJobs"
            | "ListModelCustomizationJobs",
            "ValidationException",
        ) => Some((Unsupported, Rule::Any(UNKNOWN_OPERATION))),
        ("bedrock", "ListAdvancedPromptOptimizationJobs", "ValidationException") => {
            Some((Denied, Rule::Literal(BEDROCK_NOT_PERMITTED)))
        }
        ("bedrock", "ListPromptRouters", "ValidationException") => {
            Some((Unsupported, Rule::Literal(BEDROCK_NOT_RECOGNIZED)))
        }
        ("ec2", "DescribeTrunkInterfaceAssociations", "OperationNotPermitted") => Some((
            Denied,
            Rule::ScopedAccount("User ", " is not permitted to perform this operation"),
        )),
        ("codebuild", "ListFleets", "InvalidInputException") => {
            Some((Unsupported, Rule::Literal("Unknown operation ListFleets")))
        }
        ("ec2", "DescribeCapacityBlocks" | "DescribeCapacityBlockStatus", "Unsupported") => {
            Some((Unsupported, Rule::OperationNotSupported))
        }
        ("codeguru-security", "ListScans", "FeatureNoLongerAvailableException") => {
            Some((Unsupported, Rule::Literal(CODEGURU_SECURITY_RETIRED)))
        }
        ("dynamodb", "DescribeTableReplicaAutoScaling", "ResourceNotFoundException") => {
            Some((Absent, Rule::Prefix(GLOBAL_TABLE_NOT_FOUND)))
        }
        ("docdb", "DescribeDBClusters", "InvalidParameterValue") => {
            Some((Unsupported, Rule::Literal(DOCDB_ENGINE_UNRECOGNIZED)))
        }
        ("device-farm", "ListVPCEConfigurations", "ServiceAccountException") => {
            Some((Absent, Rule::Literal(VPCE_NOT_ALLOWLISTED)))
        }
        // Reserved Instances Listings not opted in
        ("ec2", "DescribeReservedInstancesListings", "OptInRequired") => {
            Some((Absent, Rule::ReservedInstanceSeller))
        }
        // Control Tower not set up
        ("controltower", "ListEnabledControls", "ResourceNotFoundException") => Some((
            Absent,
            Rule::Literal(
                "AWS Control Tower cannot complete the operation, because you must create a landing zone first. To continue, create your landing zone from the console, or call the CreateLandingZone API.",
            ),
        )),
        ("controltower", "ListEnabledBaselines", "ValidationException") => {
            Some((Prerequisite, Rule::Any(CONTROL_TOWER_ADMIN_ROLE_MISSING)))
        }
        // Direct Connect not authorized
        ("direct-connect", "DescribeInterconnects", "DirectConnectClientException") => {
            Some((Absent, Rule::DirectConnectPartner))
        }
        // ObservabilityAdmin not enabled
        (
            "observabilityadmin",
            "ListTelemetryRules" | "ListTelemetryRulesForOrganization",
            "ValidationException",
        ) => Some((
            Absent,
            Rule::Any(&[
                "Telemetry evaluation is not enabled for the requester account",
                "Telemetry evaluation is not enabled for the organization",
            ]),
        )),
        // License Manager Linux Subscriptions not onboarded
        (
            "license-manager-linux-subscriptions",
            "ListRegisteredSubscriptionProviders"
            | "ListLinuxSubscriptions"
            | "ListLinuxSubscriptionInstances",
            "ValidationException",
        ) => Some((
            Absent,
            Rule::Literal(
                "Account needs to be onboarded to Linux subscriptions. Either the onboarding has not been requested or Linux subscriptions discovery is disabled.",
            ),
        )),
        // SSM Contacts not set up
        ("ssm-contacts", "ListRotations", "ValidationException") => Some((
            Absent,
            Rule::Literal("Invalid value provided - Account not found for the request"),
        )),
        // QuickSight not subscribed
        ("quicksight", "ListOAuthClientApplications", "ResourceNotFoundException") => Some((
            Absent,
            Rule::AccountMessage(" is not subscribed to QuickSight"),
        )),
        ("quicksight", "ListNamespaces", "ResourceNotFoundException") => Some((
            Absent,
            Rule::Any(&["Account settings not found", "Account settings not found "]),
        )),
        ("quicksight", "ListVPCConnections", "ResourceNotFoundException") => Some((
            Absent,
            Rule::ScopedAccount("Account information for account ", " is not found."),
        )),
        ("quicksight", "ListCustomPermissions", "ResourceNotFoundException") => {
            Some((Absent, Rule::QuickSightDefaultNamespace))
        }
        // Redshift Serverless not set up
        ("redshift-serverless", "ListTableRestoreStatus", "ResourceNotFoundException") => Some((
            Absent,
            Rule::Literal(
                "Workgroup and namespace not found. Set up resources with the create-namespace and create-workgroups operations.",
            ),
        )),
        // EFS no replications found
        ("efs", "DescribeReplicationConfigurations", "ReplicationNotFound") => {
            Some((Absent, Rule::Literal("No replications found.")))
        }
        // SESv2 sandbox mode
        ("sesv2", "ListImportJobs", "BadRequestException") => Some((
            Absent,
            Rule::Literal("Your account is still in the sandbox."),
        )),
        // Snowball ListClusters not available
        ("snowball", "ListClusters", "ValidationException") => Some((
            Unsupported,
            Rule::Literal("The ListClusters operation is not available for this account."),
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
