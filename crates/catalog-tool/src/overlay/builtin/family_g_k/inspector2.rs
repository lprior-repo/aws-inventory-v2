use super::policy;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let approved = vec![
        (
            "ListFilters",
            policy::query(
                policy::tags(
                    policy::enumerate("filters", policy::arn("arn")?, policy::NEXT_LOWER)?,
                    "tags",
                )?,
                &["arn"],
            )?,
        ),
        (
            "ListCisScanConfigurations",
            policy::query(
                policy::tags(
                    policy::enumerate(
                        "scanConfigurations",
                        policy::arn("scanConfigurationArn")?,
                        policy::NEXT_LOWER,
                    )?,
                    "tags",
                )?,
                &["scanConfigurationArn"],
            )?,
        ),
        policy::regional_arn_query(
            "ListCodeSecurityScanConfigurations",
            "configurations",
            "scanConfigurationArn",
            policy::NEXT_LOWER,
        )?,
        policy::regional_arn_query(
            "ListCodeSecurityIntegrations",
            "integrations",
            "integrationArn",
            policy::NEXT_LOWER,
        )?,
        (
            "ListConnectors",
            policy::query(
                policy::tags(
                    policy::enumerate("items", policy::arn("connectorArn")?, policy::NEXT_LOWER)?,
                    "tags",
                )?,
                &[
                    "connectorArn",
                    "awsConfigConnectorArn",
                    "scopeConfiguration",
                    "enablementStatus",
                ],
            )?,
        ),
        policy::regional_query(
            "ListConnectorScanConfigurations",
            "scanConfigurations",
            policy::arn("awsConfigConnectorArn")?,
            policy::NEXT_LOWER,
            &[
                "awsConfigConnectorArn",
                "connectorArns",
                "scanConfiguration",
            ],
        )?,
    ];
    policy::finish(
        "inspector2",
        approved,
        DEFERRED,
        "Filter, scan-configuration/integration and connector metadata are approved without optional filters. Full connector scope/health and scan duration structures contain IDs, enums, status and dates, not credentials or findings. Scan configuration is keyed by its AWS Config connector reference, not a fabricated Inspector ARN. Findings, code snippets, coverage and organization traversal stay unapproved. GetCisScanResultDetails requires scanArn, targetResourceId and accountId without a single approved parent supplying them, and returns findings content. GetClustersForImage requires a dynamic filter and returns scanned-image findings, not owned inventory. ListAccountPermissions exposes permission/reference data, not owned resources. ListCisScanResultsAggregatedByChecks and ListCisScanResultsAggregatedByTargetResource require scanArn from deferred ListCisScans and return finding aggregates. ListCisScans returns scan activity, not owned resources. ListCoverage and ListCoverageStatistics return scan coverage/statistics, not owned resources. ListDelegatedAdminAccounts and ListMembers expose organization/account membership, not owned resources. ListFindingAggregations and ListFindings return findings content. ListOnDemandScans requires resourceId and resourceType without a complete callable parent binding and returns scan activity. ListUsageTotals returns usage metrics, not owned resources. SearchVulnerabilities requires caller-specific filterCriteria and searches a vulnerability reference catalog.",
        &[
            (policy::DenyReason::Mutating, MUTATING),
            (policy::DenyReason::Content, CONTENT),
        ],
    )
}

const DEFERRED: &[&str] = ops![
    BatchGetAccountStatus BatchGetFindingDetails BatchGetFreeTrialInfo BatchGetMemberEc2DeepInspectionStatus DescribeOrganizationConfiguration GetCisScanReport
    GetCisScanResultDetails GetClustersForImage GetCodeSecurityIntegration GetCodeSecurityScan GetCodeSecurityScanConfiguration GetConfiguration
    GetDelegatedAdminAccount GetEc2DeepInspectionConfiguration GetEncryptionKey GetMember GetOnDemandScanStatus ListAccountPermissions
    ListCisScanResultsAggregatedByChecks ListCisScanResultsAggregatedByTargetResource ListCisScans ListCodeSecurityScanConfigurationAssociations ListCoverage ListCoverageStatistics
    ListDelegatedAdminAccounts ListFindingAggregations ListFindings ListMembers ListOnDemandScans ListTagsForResource
    ListUsageTotals SearchVulnerabilities
];

const MUTATING: &[&str] = ops![
    AssociateMember BatchAssociateCodeSecurityScanConfiguration BatchDisassociateCodeSecurityScanConfiguration BatchUpdateMemberEc2DeepInspectionStatus CancelFindingsReport CancelSbomExport
    CreateCisScanConfiguration CreateCodeSecurityIntegration CreateCodeSecurityScanConfiguration CreateConnector CreateFilter CreateFindingsReport
    CreateSbomExport DeleteCisScanConfiguration DeleteCodeSecurityIntegration DeleteCodeSecurityScanConfiguration DeleteConnector DeleteFilter
    Disable DisableDelegatedAdminAccount DisassociateMember Enable EnableDelegatedAdminAccount ResetEncryptionKey
    SendCisSessionHealth SendCisSessionTelemetry StartCisSession StartCodeSecurityScan StartOnDemandScan StopCisSession
    TagResource UntagResource UpdateCisScanConfiguration UpdateCodeSecurityIntegration UpdateCodeSecurityScanConfiguration UpdateConfiguration
    UpdateConnector UpdateConnectorScanConfiguration UpdateEc2DeepInspectionConfiguration UpdateEncryptionKey UpdateFilter UpdateOrgEc2DeepInspectionConfiguration
    UpdateOrganizationConfiguration
];

const CONTENT: &[&str] = ops![
    BatchGetCodeSnippet GetFindingsReportStatus GetSbomExport
];
