use super::*;
use std::sync::LazyLock;

const SERVICES: &[(&str, &str, &[&str])] = &[
    (
        "ec2",
        "2016-11-15",
        &["DescribeInstances", "DescribeReplaceRootVolumeTasks"],
    ),
    (
        "quicksight",
        "2018-04-01",
        &[
            "ListActionConnectors",
            "ListAgents",
            "ListApps",
            "ListApprovalPolicies",
            "ListBrands",
            "ListDlpSettings",
            "ListFlows",
            "ListLimitsProfiles",
            "ListOAuthClientApplications",
            "ListSpaces",
            "ListTemplates",
            "ListTopics",
            "ListTopicsV2",
            "ListNamespaces",
            "ListGroups",
            "ListDataSets",
            "ListRefreshSchedules",
        ],
    ),
    (
        "qbusiness",
        "2023-11-27",
        &[
            "ListApplications",
            "ListIndices",
            "ListPlugins",
            "ListWebExperiences",
            "ListRetrievers",
            "ListDataSources",
        ],
    ),
    (
        "swf",
        "2012-01-25",
        &["ListDomains", "ListActivityTypes", "ListWorkflowTypes"],
    ),
    (
        "route53globalresolver",
        "2022-09-27",
        &[
            "ListGlobalResolvers",
            "ListAccessSources",
            "ListFirewallDomainLists",
            "ListHostedZoneAssociations",
            "ListDNSViews",
            "ListFirewallRules",
        ],
    ),
    ("rbin", "2021-06-15", &["ListRules"]),
    (
        "ssm",
        "2014-11-06",
        &[
            "ListDocuments",
            "DescribeMaintenanceWindows",
            "DescribeMaintenanceWindowTargets",
        ],
    ),
    (
        "s3files",
        "2025-05-05",
        &["ListFileSystems", "ListAccessPoints"],
    ),
    (
        "sagemaker",
        "2017-07-24",
        &["ListImages", "ListImageVersions", "ListHubs"],
    ),
    (
        "sesv2",
        "2019-09-27",
        &[
            "ListEmailIdentities",
            "ListEmailIdentityCertificates",
            "ListMultiRegionEndpoints",
        ],
    ),
    (
        "notifications",
        "2018-05-10",
        &[
            "ListNotificationConfigurations",
            "ListManagedNotificationConfigurations",
            "ListNotificationHubs",
            "ListEventRules",
            "ListManagedNotificationChannelAssociations",
        ],
    ),
    ("guardduty", "2017-11-28", &["ListCustomDetectionRules"]),
    ("billingconductor", "2021-07-30", &["ListPricingPlans"]),
    ("ram", "2018-01-04", &["ListPermissions"]),
    (
        "route53-recovery-control-config",
        "2020-11-02",
        &["ListControlPanels", "ListSafetyRules"],
    ),
    (
        "s3tables",
        "2018-05-10",
        &["ListTableBuckets", "ListNamespaces"],
    ),
    (
        "qconnect",
        "2020-10-19",
        &["ListAssistants", "ListAIPrompts", "ListAIPromptVersions"],
    ),
    ("securitylake", "2018-05-10", &["ListDataLakes"]),
    (
        "service-catalog",
        "2015-12-10",
        &[
            "ListPortfolios",
            "ListPrincipalsForPortfolio",
            "ListConstraintsForPortfolio",
        ],
    ),
    ("s3", "2006-03-01", &["ListDirectoryBuckets"]),
    ("rds", "2014-10-31", &["DescribeDBSnapshots"]),
    ("route-53", "2013-04-01", &["ListHostedZones", "GetDNSSEC"]),
    ("kms", "2014-11-01", &["ListKeys"]),
];
#[derive(Clone, Debug)]
struct CatalogError(String);

impl std::fmt::Display for CatalogError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for CatalogError {}

static CATALOG: LazyLock<Result<Vec<u8>, CatalogError>> =
    LazyLock::new(|| compile().map_err(|error| CatalogError(error.to_string())));

pub(super) fn catalog() -> TestResult<RuntimeCatalog<'static>> {
    match &*CATALOG {
        Ok(bytes) => Ok(RuntimeCatalog::from_bytes(bytes)?),
        Err(error) => Err(format!("pinned QS policy fixture failed: {error}").into()),
    }
}

fn compile() -> TestResult<Vec<u8>> {
    crate::execution::test_catalog::compile_services(SERVICES)
}

pub(super) fn plan<'a, 'c>(
    catalog: &'a RuntimeCatalog<'c>,
    service: &str,
    operation: &str,
) -> TestResult<&'a CallablePlan<'c>> {
    catalog
        .lookup(service, operation)
        .ok_or_else(|| format!("missing production plan {service}.{operation}").into())
}
