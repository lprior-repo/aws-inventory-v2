use super::policy;

reviewed_service! {
    "inspector2", vec![
        (
            "ListFilters",
            policy::tagged_listing_for(
                "filters",
                policy::arn("arn")?,
                policy::NEXT_LOWER,
                "tags",
                &["arn"],
            )?,
        ),
        (
            "ListCisScanConfigurations",
            policy::tagged_listing_for(
                "scanConfigurations",
                policy::arn("scanConfigurationArn")?,
                policy::NEXT_LOWER,
                "tags",
                &["scanConfigurationArn"],
            )?,
        ),
        regional!(ListCodeSecurityScanConfigurations => "configurations", arn(
            "scanConfigurationArn"
        ), policy::NEXT_LOWER)?,
        regional!(ListCodeSecurityIntegrations => "integrations", arn("integrationArn"), policy::NEXT_LOWER)?,
        (
            "ListConnectors",
            policy::tagged_listing_for(
                "items",
                policy::arn("connectorArn")?,
                policy::NEXT_LOWER,
                "tags",
                &[
                    "connectorArn",
                    "awsConfigConnectorArn",
                    "scopeConfiguration",
                    "enablementStatus",
                ],
            )?,
        ),
        regional!(ListConnectorScanConfigurations => "scanConfigurations", arn(
            "awsConfigConnectorArn", "connectorArns", "scanConfiguration"
        ), policy::NEXT_LOWER)?,
    ];
    defer "Filter, scan-configuration/integration and connector metadata are approved without optional filters. Full connector scope/health and scan duration structures contain IDs, enums, status and dates, not credentials or findings. Scan configuration is keyed by its AWS Config connector reference, not a fabricated Inspector ARN. Findings, code snippets, coverage and organization traversal stay unapproved. GetCisScanResultDetails requires scanArn, targetResourceId and accountId without a single approved parent supplying them, and returns findings content. GetClustersForImage requires a dynamic filter and returns scanned-image findings, not owned inventory. ListAccountPermissions exposes permission/reference data, not owned resources. ListCisScanResultsAggregatedByChecks and ListCisScanResultsAggregatedByTargetResource require scanArn from deferred ListCisScans and return finding aggregates. ListCisScans returns scan activity, not owned resources. ListCoverage and ListCoverageStatistics return scan coverage/statistics, not owned resources. ListDelegatedAdminAccounts and ListMembers expose organization/account membership, not owned resources. ListFindingAggregations and ListFindings return findings content. ListOnDemandScans requires resourceId and resourceType without a complete callable parent binding and returns scan activity. ListUsageTotals returns usage metrics, not owned resources. SearchVulnerabilities requires caller-specific filterCriteria and searches a vulnerability reference catalog." => [
        BatchGetAccountStatus BatchGetFindingDetails BatchGetFreeTrialInfo
        BatchGetMemberEc2DeepInspectionStatus DescribeOrganizationConfiguration GetCisScanReport
        GetCisScanResultDetails GetClustersForImage GetCodeSecurityIntegration GetCodeSecurityScan
        GetCodeSecurityScanConfiguration GetConfiguration GetDelegatedAdminAccount
        GetEc2DeepInspectionConfiguration GetEncryptionKey GetMember GetOnDemandScanStatus
        ListAccountPermissions ListCisScanResultsAggregatedByChecks
        ListCisScanResultsAggregatedByTargetResource ListCisScans
        ListCodeSecurityScanConfigurationAssociations ListCoverage ListCoverageStatistics
        ListDelegatedAdminAccounts ListFindingAggregations ListFindings ListMembers ListOnDemandScans
        ListTagsForResource ListUsageTotals SearchVulnerabilities
    ];
    Mutating => [
        AssociateMember BatchAssociateCodeSecurityScanConfiguration
        BatchDisassociateCodeSecurityScanConfiguration BatchUpdateMemberEc2DeepInspectionStatus
        CancelFindingsReport CancelSbomExport CreateCisScanConfiguration CreateCodeSecurityIntegration
        CreateCodeSecurityScanConfiguration CreateConnector CreateFilter CreateFindingsReport
        CreateSbomExport DeleteCisScanConfiguration DeleteCodeSecurityIntegration
        DeleteCodeSecurityScanConfiguration DeleteConnector DeleteFilter Disable
        DisableDelegatedAdminAccount DisassociateMember Enable EnableDelegatedAdminAccount
        ResetEncryptionKey SendCisSessionHealth SendCisSessionTelemetry StartCisSession
        StartCodeSecurityScan StartOnDemandScan StopCisSession TagResource UntagResource
        UpdateCisScanConfiguration UpdateCodeSecurityIntegration UpdateCodeSecurityScanConfiguration
        UpdateConfiguration UpdateConnector UpdateConnectorScanConfiguration
        UpdateEc2DeepInspectionConfiguration UpdateEncryptionKey UpdateFilter
        UpdateOrgEc2DeepInspectionConfiguration UpdateOrganizationConfiguration
    ];
    Content => [BatchGetCodeSnippet GetFindingsReportStatus GetSbomExport];
}
