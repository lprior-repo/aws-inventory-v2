use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![(
        "ListAssessmentFrameworks",
        OperationOverlay {
            fixed: [(
                path("frameworkType")?,
                FixedValue::String("Custom".to_owned()),
            )]
            .into_iter()
            .collect(),
            ..super::regional_arn(
                "frameworkMetadataList",
                "arn",
                Some(("nextToken", "nextToken")),
            )?
        },
    )])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        key_listing(
            "ListAssessmentReports",
            "assessmentReports",
            "id",
            "nextToken",
        )?,
        key_listing("ListAssessments", "assessmentMetadata", "id", "nextToken")?,
        (
            "ListControls",
            OperationOverlay {
                fixed: [(
                    path("controlType")?,
                    FixedValue::String("Custom".to_owned()),
                )]
                .into_iter()
                .collect(),
                ..super::regional_arn(
                    "controlMetadataList",
                    "arn",
                    Some(("nextToken", "nextToken")),
                )?
            },
        ),
    ])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AssociateAssessmentReportEvidenceFolder",
    "BatchAssociateAssessmentReportEvidence",
    "BatchCreateDelegationByAssessment",
    "BatchDeleteDelegationByAssessment",
    "BatchDisassociateAssessmentReportEvidence",
    "BatchImportEvidenceToAssessmentControl",
    "CreateAssessment",
    "CreateAssessmentFramework",
    "CreateAssessmentReport",
    "CreateControl",
    "DeleteAssessment",
    "DeleteAssessmentFramework",
    "DeleteAssessmentFrameworkShare",
    "DeleteAssessmentReport",
    "DeleteControl",
    "DisassociateAssessmentReportEvidenceFolder",
    "GetAssessment",
    "GetAssessmentFramework",
    "GetAssessmentReportUrl",
    "GetChangeLogs",
    "GetControl",
    "GetEvidence",
    "GetEvidenceByEvidenceFolder",
    "GetEvidenceFolder",
    "GetEvidenceFoldersByAssessment",
    "GetEvidenceFoldersByAssessmentControl",
    "GetInsightsByAssessment",
    "GetSettings",
    "ListAssessmentControlInsightsByControlDomain",
    "ListAssessmentFrameworkShareRequests",
    "ListControlDomainInsightsByAssessment",
    "ListControlInsightsByControlDomain",
    "ListKeywordsForDataSource",
    "ListTagsForResource",
    "RegisterOrganizationAdminAccount",
    "StartAssessmentFrameworkShare",
    "TagResource",
    "UntagResource",
    "UpdateAssessment",
    "UpdateAssessmentControl",
    "UpdateAssessmentControlSetStatus",
    "UpdateAssessmentFramework",
    "UpdateAssessmentFrameworkShare",
    "UpdateAssessmentStatus",
    "UpdateControl",
    "ValidateAssessmentReportIntegrity",
];

reviewed_deferrals! {
    "DeregisterAccount" => Output("status", "Deregisters an account in Audit Manager. Before you deregister, you can use the UpdateSettings API operation to set your preferred data retention policy. By default, Audit Manager retains your data. If you want to delete your…"),
    "DeregisterOrganizationAdminAccount" => Output("not an inventory record", "Removes the specified Amazon Web Services account as a delegated administrator for Audit Manager. When you remove a delegated administrator from your Audit Manager settings, you continue to have access to the evidence that you…"),
    "GetAccountStatus" => Output("status", "Gets the registration status of an account in Audit Manager."),
    "GetDelegations" => Output("delegations", "Gets a list of delegations from an audit owner to a delegate."),
    "GetEvidenceFileUploadUrl" => Requires(&["fileName"], "Creates a presigned Amazon S3 URL that can be used to upload a file as manual evidence. For instructions on how to use this operation, see Upload a file from your browser in the Audit Manager User Guide . The following…"),
    "GetInsights" => Output("insights", "Gets the latest analytics data for all your current active assessments."),
    "GetOrganizationAdminAccount" => Output("adminAccountId, organizationId", "Gets the name of the delegated Amazon Web Services administrator account for a specified organization."),
    "GetServicesInScope" => Output("serviceMetadata", "Gets a list of the Amazon Web Services services from which Audit Manager can collect evidence. Audit Manager defines which Amazon Web Services services are in scope for an assessment. Audit Manager infers this scope by examining…"),
    "ListControlDomainInsights" => Output("controlDomainInsights", "Lists the latest analytics data for control domains across all of your active assessments. Audit Manager supports the control domains that are provided by Amazon Web Services Control Catalog. For information about how to find a…"),
    "ListNotifications" => Output("notifications", "Returns a list of all Audit Manager notifications."),
    "RegisterAccount" => Output("status", "Enables Audit Manager for the specified Amazon Web Services account."),
    "UpdateSettings" => Output("settings", "Updates Audit Manager settings for the current account."),
}
