use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateBackupSelection",
            deferred_missing_binding(
                &["BackupPlanId", "BackupSelection"],
                "Creates a JSON document that specifies a set of resources to assign to a backup plan. For examples, see Assigning resources programmatically .",
            ),
        ),
        (
            "DeleteBackupSelection",
            deferred_missing_binding(
                &["BackupPlanId", "SelectionId"],
                "Deletes the resource selection associated with a backup plan that is specified by the SelectionId .",
            ),
        ),
        (
            "DescribeBackupJob",
            deferred_missing_binding(
                &["BackupJobId"],
                "Returns backup job details for the specified BackupJobId .",
            ),
        ),
        (
            "DescribeBackupVault",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("BackupVaultName")?,
                    Binding::From {
                        operation: name("ListBackupVaults")?,
                        path: path("BackupVaultName")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("BackupVaultArn")?],
                ..read(
                    "$",
                    Identity::Arn(path("BackupVaultArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DescribeFramework",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("FrameworkName")?,
                    Binding::From {
                        operation: name("ListFrameworks")?,
                        path: path("FrameworkName")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("FrameworkArn")?],
                ..read(
                    "$",
                    Identity::Arn(path("FrameworkArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "DescribeGlobalSettings",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is GlobalSettings, LastUpdateTime; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Describes whether the Amazon Web Services account has enabled different cross-account management options, including cross-account backup, multi-party approval, and delegated administrator. Returns an error if the account is not a…",
            ),
        ),
        (
            "DescribeRegionSettings",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is ResourceTypeOptInPreference, ResourceTypeManagementPreference; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns the current service opt-in settings for the Region. If service opt-in is enabled for a service, Backup tries to protect that service's resources in this Region, when the resource is included in an on-demand backup or…",
            ),
        ),
        (
            "DescribeReportJob",
            deferred_missing_binding(
                &["ReportJobId"],
                "Returns the details associated with creating a report as specified by its ReportJobId .",
            ),
        ),
        (
            "DescribeReportPlan",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("ReportPlanName")?,
                    Binding::From {
                        operation: name("ListReportPlans")?,
                        path: path("ReportPlanName")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("ReportPlanArn")?],
                ..read(
                    "ReportPlan",
                    Identity::Arn(path("ReportPlanArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetBackupPlan",
            deferred_missing_binding(
                &["BackupPlanId"],
                "Returns BackupPlan details for the specified BackupPlanId . The details are the body of a backup plan in JSON format, in addition to plan metadata.",
            ),
        ),
        (
            "GetRestoreTestingPlan",
            deferred_missing_binding(
                &["RestoreTestingPlanName"],
                "Returns RestoreTestingPlan details for the specified RestoreTestingPlanName . The details are the body of a restore testing plan in JSON format, in addition to plan metadata.",
            ),
        ),
        (
            "GetSupportedResourceTypes",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is ResourceTypes; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns the Amazon Web Services resource types supported by Backup.",
            ),
        ),
        (
            "GetTieringConfiguration",
            deferred_missing_binding(
                &["TieringConfigurationName"],
                "Returns TieringConfiguration details for the specified TieringConfigurationName . The details are the body of a tiering configuration in JSON format, in addition to configuration metadata.",
            ),
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListBackupAccessPoints",
            OperationOverlay {
                queryable: vec![path("AccessPointArn")?],
                ..read(
                    "BackupAccessPoints",
                    Identity::Arn(path("AccessPointArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListBackupJobSummaries",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is BackupJobSummaries, AggregationPeriod; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: This is a request for a summary of backup jobs created or running within the most recent 14 days. You can include parameters AccountID, State, ResourceType, MessageCategory, AggregationPeriod, MaxResults, or NextToken to filter…",
            ),
        ),
        (
            "ListBackupJobs",
            OperationOverlay {
                queryable: vec![path("BackupJobId")?],
                ..read(
                    "BackupJobs",
                    Identity::Key(vec![path("BackupJobId")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListBackupPlanTemplates",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is BackupPlanTemplatesList; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists the backup plan templates.",
            ),
        ),
        (
            "ListBackupPlans",
            OperationOverlay {
                queryable: vec![path("BackupPlanArn")?],
                ..read(
                    "BackupPlansList",
                    Identity::Arn(path("BackupPlanArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListBackupSelections",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("BackupPlanId")?,
                    Binding::From {
                        operation: name("ListBackupPlans")?,
                        path: path("BackupPlanId")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("BackupPlanId")?, path("SelectionId")?],
                ..read(
                    "BackupSelectionsList",
                    Identity::Key(vec![path("BackupPlanId")?, path("SelectionId")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListBackupVaults",
            OperationOverlay {
                queryable: vec![path("BackupVaultArn")?],
                ..read(
                    "BackupVaultList",
                    Identity::Arn(path("BackupVaultArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListCopyJobSummaries",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is CopyJobSummaries, AggregationPeriod; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: This request obtains a list of copy jobs created or running within the the most recent 14 days. You can include parameters AccountID, State, ResourceType, MessageCategory, AggregationPeriod, MaxResults, or NextToken to filter…",
            ),
        ),
        (
            "ListCopyJobs",
            OperationOverlay {
                queryable: vec![path("CopyJobId")?],
                ..read(
                    "CopyJobs",
                    Identity::Key(vec![path("CopyJobId")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListFrameworks",
            OperationOverlay {
                queryable: vec![path("FrameworkArn")?],
                ..read(
                    "Frameworks",
                    Identity::Arn(path("FrameworkArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListIndexedRecoveryPoints",
            OperationOverlay {
                queryable: vec![path("RecoveryPointArn")?],
                ..read(
                    "IndexedRecoveryPoints",
                    Identity::Arn(path("RecoveryPointArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_3() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListLegalHolds",
            OperationOverlay {
                queryable: vec![path("LegalHoldArn")?],
                ..read(
                    "LegalHolds",
                    Identity::Arn(path("LegalHoldArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListProtectedResources",
            OperationOverlay {
                queryable: vec![path("ResourceArn")?],
                ..read(
                    "Results",
                    Identity::Arn(path("ResourceArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListRecoveryPointsByBackupVault",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("BackupVaultName")?,
                    Binding::From {
                        operation: name("ListBackupVaults")?,
                        path: path("BackupVaultName")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("RecoveryPointArn")?],
                ..read(
                    "RecoveryPoints",
                    Identity::Arn(path("RecoveryPointArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListReportJobs",
            OperationOverlay {
                queryable: vec![path("ReportJobId")?],
                ..read(
                    "ReportJobs",
                    Identity::Key(vec![path("ReportJobId")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListReportPlans",
            OperationOverlay {
                queryable: vec![path("ReportPlanArn")?],
                ..read(
                    "ReportPlans",
                    Identity::Arn(path("ReportPlanArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListRestoreJobSummaries",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is RestoreJobSummaries, AggregationPeriod; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: This request obtains a summary of restore jobs created or running within the the most recent 14 days. You can include parameters AccountID, State, ResourceType, AggregationPeriod, MaxResults, or NextToken to filter results. This…",
            ),
        ),
        (
            "ListRestoreJobs",
            OperationOverlay {
                queryable: vec![path("RestoreJobId")?],
                ..read(
                    "RestoreJobs",
                    Identity::Key(vec![path("RestoreJobId")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListRestoreJobsByProtectedResource",
            deferred_missing_binding(
                &["ResourceArn"],
                "This returns restore jobs that contain the specified protected resource. You must include ResourceArn . You can optionally include NextToken , ByStatus , MaxResults , ByRecoveryPointCreationDateAfter , and…",
            ),
        ),
    ])
}

pub(super) fn part_4() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListRestoreTestingPlans",
            OperationOverlay {
                queryable: vec![path("RestoreTestingPlanArn")?],
                ..read(
                    "RestoreTestingPlans",
                    Identity::Arn(path("RestoreTestingPlanArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListRestoreTestingSelections",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("RestoreTestingPlanName")?,
                    Binding::From {
                        operation: name("ListRestoreTestingPlans")?,
                        path: path("RestoreTestingPlanName")?,
                    },
                )]
                .into_iter()
                .collect(),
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
        (
            "ListScanJobSummaries",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is ScanJobSummaries, AggregationPeriod; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: This is a request for a summary of scan jobs created or running within the most recent 14 days.",
            ),
        ),
        (
            "ListScanJobs",
            OperationOverlay {
                queryable: vec![path("ScanJobId")?],
                ..read(
                    "ScanJobs",
                    Identity::Key(vec![path("ScanJobId")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListTags",
            deferred_missing_binding(
                &["ResourceArn"],
                "Returns the tags assigned to the resource, such as a target recovery point, backup plan, or backup vault. This operation returns results depending on the resource type used in the value for resourceArn . For example, recovery…",
            ),
        ),
        (
            "ListTieringConfigurations",
            OperationOverlay {
                queryable: vec![path("TieringConfigurationArn")?],
                ..read(
                    "TieringConfigurations",
                    Identity::Arn(path("TieringConfigurationArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "PutRestoreValidationResult",
            deferred_missing_binding(
                &["RestoreJobId", "ValidationStatus"],
                "This request allows you to send your independent self-run restore test validation results. RestoreJobId and ValidationStatus are required. Optionally, you can input a ValidationStatusMessage .",
            ),
        ),
        (
            "UpdateGlobalSettings",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Updates whether the Amazon Web Services account has enabled different cross-account management options, including cross-account backup, multi-party approval, and delegated administrator. Returns an error if the account is not an…",
            ),
        ),
        (
            "UpdateRegionSettings",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Updates the current service opt-in settings for the Region. Use the DescribeRegionSettings API to determine the resource types that are supported.",
            ),
        ),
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
