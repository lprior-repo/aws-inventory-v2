use super::TestResult;
use std::sync::LazyLock;

static CATALOG: LazyLock<Result<Vec<u8>, String>> =
    LazyLock::new(|| compile().map_err(|error| error.to_string()));

pub(super) fn bytes() -> TestResult<&'static [u8]> {
    CATALOG
        .as_ref()
        .map(Vec::as_slice)
        .map_err(|error| error.clone().into())
}

fn compile() -> TestResult<Vec<u8>> {
    crate::execution::test_catalog::compile_services(&[
        (
            "vpc-lattice",
            "2022-11-30",
            &[
                "ListServices",
                "ListServiceNetworks",
                "ListListeners",
                "ListTargetGroups",
                "ListAccessLogSubscriptions",
                "ListRules",
                "ListTargets",
            ][..],
        ),
        ("cloudwatch-logs", "2014-03-28", &["DescribeLogGroups"][..]),
        ("firehose", "2015-08-04", &["ListDeliveryStreams"][..]),
        ("s3", "2006-03-01", &["ListBuckets"][..]),
        (
            "workmail",
            "2017-10-01",
            &[
                "ListOrganizations",
                "ListGroups",
                "ListUsers",
                "ListResources",
                "ListImpersonationRoles",
                "ListMailDomains",
                "ListAvailabilityConfigurations",
                "ListMobileDeviceAccessOverrides",
                "ListPersonalAccessTokens",
                "ListAccessControlRules",
                "ListMobileDeviceAccessRules",
                "ListGroupMembers",
                "ListResourceDelegates",
                "ListAliases",
                "ListGroupsForEntity",
                "ListMailboxPermissions",
            ][..],
        ),
        (
            "wellarchitected",
            "2020-03-31",
            &["ListLenses", "ListAgentProfiles", "ListAgentGoals"][..],
        ),
        (
            "wisdom",
            "2020-10-19",
            &[
                "ListKnowledgeBases",
                "ListContents",
                "ListQuickResponses",
                "ListImportJobs",
            ][..],
        ),
        ("wickr", "2024-02-01", &["ListNetworks", "ListBots"][..]),
        (
            "voice-id",
            "2021-09-27",
            &[
                "ListDomains",
                "ListWatchlists",
                "ListSpeakers",
                "ListFraudsters",
                "ListFraudsterRegistrationJobs",
                "ListSpeakerEnrollmentJobs",
            ][..],
        ),
        (
            "workspaces",
            "2015-04-08",
            &[
                "DescribeWorkspaceDirectories",
                "DescribeConnectClientAddIns",
                "DescribeWorkspacesPools",
                "DescribeWorkspacesPoolSessions",
                "DescribeApplications",
                "DescribeApplicationAssociations",
                "DescribeWorkspaceBundles",
                "DescribeBundleAssociations",
                "DescribeWorkspaceImages",
                "DescribeImageAssociations",
                "DescribeWorkspaces",
                "DescribeWorkspaceAssociations",
            ][..],
        ),
        (
            "wafv2",
            "2019-07-29",
            &[
                "ListWebACLs",
                "GetWebACL",
                "ListIPSets",
                "GetIPSet",
                "ListRegexPatternSets",
                "GetRegexPatternSet",
                "ListRuleGroups",
                "GetRuleGroup",
                "ListManagedRuleSets",
                "GetManagedRuleSet",
                "ListLoggingConfigurations",
                "GetLoggingConfiguration",
            ][..],
        ),
        (
            "waf",
            "2015-08-24",
            &["ListLoggingConfigurations", "ListWebACLs", "GetWebACL"][..],
        ),
        (
            "waf-regional",
            "2016-11-28",
            &[
                "ListLoggingConfigurations",
                "ListWebACLs",
                "GetWebACL",
                "ListResourcesForWebACL",
            ][..],
        ),
    ])
}
