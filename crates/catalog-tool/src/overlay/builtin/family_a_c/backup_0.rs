use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![(
        "DescribeBackupVault",
        OperationOverlay {
            class: Some(OverlayClass::Expand),
            bind: from_binding("BackupVaultName", "ListBackupVaults", "BackupVaultName")?,
            queryable: vec![path("BackupVaultArn")?],
            ..super::regional_arn("$", "BackupVaultArn", None)?
        },
    )])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DescribeFramework",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("FrameworkName", "ListFrameworks", "FrameworkName")?,
                queryable: vec![path("FrameworkArn")?],
                ..super::regional_arn("$", "FrameworkArn", None)?
            },
        ),
        (
            "DescribeReportPlan",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("ReportPlanName", "ListReportPlans", "ReportPlanName")?,
                queryable: vec![path("ReportPlanArn")?],
                ..super::regional_arn("ReportPlan", "ReportPlanArn", None)?
            },
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        arn_listing(
            "ListBackupAccessPoints",
            "BackupAccessPoints",
            "AccessPointArn",
            "NextToken",
        )?,
        key_listing("ListBackupJobs", "BackupJobs", "BackupJobId", "NextToken")?,
        arn_listing(
            "ListBackupPlans",
            "BackupPlansList",
            "BackupPlanArn",
            "NextToken",
        )?,
        (
            "ListBackupSelections",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("BackupPlanId", "ListBackupPlans", "BackupPlanId")?,
                queryable: vec![path("BackupPlanId")?, path("SelectionId")?],
                ..read(
                    "BackupSelectionsList",
                    Identity::Key(vec![path("BackupPlanId")?, path("SelectionId")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        arn_listing(
            "ListBackupVaults",
            "BackupVaultList",
            "BackupVaultArn",
            "NextToken",
        )?,
        key_listing("ListCopyJobs", "CopyJobs", "CopyJobId", "NextToken")?,
        arn_listing("ListFrameworks", "Frameworks", "FrameworkArn", "NextToken")?,
        arn_listing(
            "ListIndexedRecoveryPoints",
            "IndexedRecoveryPoints",
            "RecoveryPointArn",
            "NextToken",
        )?,
    ])
}

pub(super) fn part_3() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        arn_listing("ListLegalHolds", "LegalHolds", "LegalHoldArn", "NextToken")?,
        arn_listing(
            "ListProtectedResources",
            "Results",
            "ResourceArn",
            "NextToken",
        )?,
        (
            "ListRecoveryPointsByBackupVault",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("BackupVaultName", "ListBackupVaults", "BackupVaultName")?,
                queryable: vec![path("RecoveryPointArn")?],
                ..super::regional_arn(
                    "RecoveryPoints",
                    "RecoveryPointArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        key_listing("ListReportJobs", "ReportJobs", "ReportJobId", "NextToken")?,
        arn_listing(
            "ListReportPlans",
            "ReportPlans",
            "ReportPlanArn",
            "NextToken",
        )?,
        key_listing(
            "ListRestoreJobs",
            "RestoreJobs",
            "RestoreJobId",
            "NextToken",
        )?,
    ])
}

pub(super) fn part_4() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        arn_listing(
            "ListRestoreTestingPlans",
            "RestoreTestingPlans",
            "RestoreTestingPlanArn",
            "NextToken",
        )?,
        (
            "ListRestoreTestingSelections",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding(
                    "RestoreTestingPlanName",
                    "ListRestoreTestingPlans",
                    "RestoreTestingPlanName",
                )?,
                queryable: vec![
                    path("RestoreTestingPlanName")?,
                    path("RestoreTestingSelectionName")?,
                ],
                ..read(
                    "RestoreTestingSelections",
                    Identity::Key(vec![
                        path("RestoreTestingPlanName")?,
                        path("RestoreTestingSelectionName")?,
                    ]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        key_listing("ListScanJobs", "ScanJobs", "ScanJobId", "NextToken")?,
        arn_listing(
            "ListTieringConfigurations",
            "TieringConfigurations",
            "TieringConfigurationArn",
            "NextToken",
        )?,
    ])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AssociateBackupVaultMpaApprovalTeam",
    "CancelLegalHold",
    "CreateBackupAccessPoint",
    "CreateBackupPlan",
    "CreateBackupVault",
    "CreateFramework",
    "CreateLegalHold",
    "CreateLogicallyAirGappedBackupVault",
    "CreateReportPlan",
    "CreateRestoreAccessBackupVault",
    "CreateRestoreTestingPlan",
    "CreateRestoreTestingSelection",
    "CreateTieringConfiguration",
    "DeleteBackupAccessPoint",
    "DeleteBackupPlan",
    "DeleteBackupVault",
    "DeleteBackupVaultAccessPolicy",
    "DeleteBackupVaultLockConfiguration",
    "DeleteBackupVaultNotifications",
    "DeleteFramework",
    "DeleteRecoveryPoint",
    "DeleteReportPlan",
    "DeleteRestoreTestingPlan",
    "DeleteRestoreTestingSelection",
    "DeleteTieringConfiguration",
    "DescribeBackupAccessPoint",
    "DescribeCopyJob",
    "DescribeProtectedResource",
    "DescribeRecoveryPoint",
    "DescribeRestoreJob",
    "DescribeScanJob",
    "DisassociateBackupVaultMpaApprovalTeam",
    "DisassociateRecoveryPoint",
    "DisassociateRecoveryPointFromParent",
    "ExportBackupPlanTemplate",
    "GetBackupPlanFromJSON",
    "GetBackupPlanFromTemplate",
    "GetBackupSelection",
    "GetBackupVaultAccessPolicy",
    "GetBackupVaultNotifications",
    "GetLegalHold",
    "GetPITRMalwareScanResults",
    "GetRecoveryPointIndexDetails",
    "GetRecoveryPointRestoreMetadata",
    "GetRestoreJobMetadata",
    "GetRestoreTestingInferredMetadata",
    "GetRestoreTestingSelection",
    "ListBackupAccessPointsByRecoveryPoint",
    "ListBackupAccessPointsByResource",
    "ListBackupPlanVersions",
    "ListProtectedResourcesByBackupVault",
    "ListRecoveryPointsByLegalHold",
    "ListRecoveryPointsByResource",
    "ListRestoreAccessBackupVaults",
    "PutBackupVaultAccessPolicy",
    "PutBackupVaultLockConfiguration",
    "PutBackupVaultNotifications",
    "RevokeRestoreAccessBackupVault",
    "StartBackupJob",
    "StartCopyJob",
    "StartReportJob",
    "StartRestoreJob",
    "StartScanJob",
    "StopBackupJob",
    "TagResource",
    "UntagResource",
    "UpdateBackupPlan",
    "UpdateFramework",
    "UpdateRecoveryPointIndexSettings",
    "UpdateRecoveryPointLifecycle",
    "UpdateReportPlan",
    "UpdateRestoreTestingPlan",
    "UpdateRestoreTestingSelection",
    "UpdateTieringConfiguration",
];

reviewed_deferrals! {
    "CreateBackupSelection" => Requires(&["BackupPlanId", "BackupSelection"], "Creates a JSON document that specifies a set of resources to assign to a backup plan. For examples, see Assigning resources programmatically ."),
    "DeleteBackupSelection" => Requires(&["BackupPlanId", "SelectionId"], "Deletes the resource selection associated with a backup plan that is specified by the SelectionId ."),
    "DescribeBackupJob" => Requires(&["BackupJobId"], "Returns backup job details for the specified BackupJobId ."),
    "DescribeGlobalSettings" => Output("GlobalSettings, LastUpdateTime", "Describes whether the Amazon Web Services account has enabled different cross-account management options, including cross-account backup, multi-party approval, and delegated administrator. Returns an error if the account is not a…"),
    "DescribeRegionSettings" => Output("ResourceTypeOptInPreference, ResourceTypeManagementPreference", "Returns the current service opt-in settings for the Region. If service opt-in is enabled for a service, Backup tries to protect that service's resources in this Region, when the resource is included in an on-demand backup or…"),
    "DescribeReportJob" => Requires(&["ReportJobId"], "Returns the details associated with creating a report as specified by its ReportJobId ."),
    "GetBackupPlan" => Requires(&["BackupPlanId"], "Returns BackupPlan details for the specified BackupPlanId . The details are the body of a backup plan in JSON format, in addition to plan metadata."),
    "GetRestoreTestingPlan" => Requires(&["RestoreTestingPlanName"], "Returns RestoreTestingPlan details for the specified RestoreTestingPlanName . The details are the body of a restore testing plan in JSON format, in addition to plan metadata."),
    "GetSupportedResourceTypes" => Output("ResourceTypes", "Returns the Amazon Web Services resource types supported by Backup."),
    "GetTieringConfiguration" => Requires(&["TieringConfigurationName"], "Returns TieringConfiguration details for the specified TieringConfigurationName . The details are the body of a tiering configuration in JSON format, in addition to configuration metadata."),
    "ListBackupJobSummaries" => Output("BackupJobSummaries, AggregationPeriod", "This is a request for a summary of backup jobs created or running within the most recent 14 days. You can include parameters AccountID, State, ResourceType, MessageCategory, AggregationPeriod, MaxResults, or NextToken to filter…"),
    "ListBackupPlanTemplates" => Output("BackupPlanTemplatesList", "Lists the backup plan templates."),
    "ListCopyJobSummaries" => Output("CopyJobSummaries, AggregationPeriod", "This request obtains a list of copy jobs created or running within the the most recent 14 days. You can include parameters AccountID, State, ResourceType, MessageCategory, AggregationPeriod, MaxResults, or NextToken to filter…"),
    "ListRestoreJobSummaries" => Output("RestoreJobSummaries, AggregationPeriod", "This request obtains a summary of restore jobs created or running within the the most recent 14 days. You can include parameters AccountID, State, ResourceType, AggregationPeriod, MaxResults, or NextToken to filter results. This…"),
    "ListRestoreJobsByProtectedResource" => Requires(&["ResourceArn"], "This returns restore jobs that contain the specified protected resource. You must include ResourceArn . You can optionally include NextToken , ByStatus , MaxResults , ByRecoveryPointCreationDateAfter , and…"),
    "ListScanJobSummaries" => Output("ScanJobSummaries, AggregationPeriod", "This is a request for a summary of scan jobs created or running within the most recent 14 days."),
    "ListTags" => Requires(&["ResourceArn"], "Returns the tags assigned to the resource, such as a target recovery point, backup plan, or backup vault. This operation returns results depending on the resource type used in the value for resourceArn . For example, recovery…"),
    "PutRestoreValidationResult" => Requires(&["RestoreJobId", "ValidationStatus"], "This request allows you to send your independent self-run restore test validation results. RestoreJobId and ValidationStatus are required. Optionally, you can input a ValidationStatusMessage ."),
    "UpdateGlobalSettings" => Output("not an inventory record", "Updates whether the Amazon Web Services account has enabled different cross-account management options, including cross-account backup, multi-party approval, and delegated administrator. Returns an error if the account is not an…"),
    "UpdateRegionSettings" => Output("not an inventory record", "Updates the current service opt-in settings for the Region. Use the DescribeRegionSettings API to determine the resource types that are supported."),
}
