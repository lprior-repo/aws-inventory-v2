use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DeregisterAccount",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is status; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Deregisters an account in Audit Manager. Before you deregister, you can use the UpdateSettings API operation to set your preferred data retention policy. By default, Audit Manager retains your data. If you want to delete your…",
            ),
        ),
        (
            "DeregisterOrganizationAdminAccount",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Removes the specified Amazon Web Services account as a delegated administrator for Audit Manager. When you remove a delegated administrator from your Audit Manager settings, you continue to have access to the evidence that you…",
            ),
        ),
        (
            "GetAccountStatus",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is status; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Gets the registration status of an account in Audit Manager.",
            ),
        ),
        (
            "GetDelegations",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is delegations; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Gets a list of delegations from an audit owner to a delegate.",
            ),
        ),
        (
            "GetEvidenceFileUploadUrl",
            deferred_missing_binding(
                &["fileName"],
                "Creates a presigned Amazon S3 URL that can be used to upload a file as manual evidence. For instructions on how to use this operation, see Upload a file from your browser in the Audit Manager User Guide . The following…",
            ),
        ),
        (
            "GetInsights",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is insights; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Gets the latest analytics data for all your current active assessments.",
            ),
        ),
        (
            "GetOrganizationAdminAccount",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is adminAccountId, organizationId; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Gets the name of the delegated Amazon Web Services administrator account for a specified organization.",
            ),
        ),
        (
            "GetServicesInScope",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is serviceMetadata; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Gets a list of the Amazon Web Services services from which Audit Manager can collect evidence. Audit Manager defines which Amazon Web Services services are in scope for an assessment. Audit Manager infers this scope by examining…",
            ),
        ),
        (
            "ListAssessmentFrameworks",
            OperationOverlay {
                fixed: [(
                    path("frameworkType")?,
                    FixedValue::String("Custom".to_owned()),
                )]
                .into_iter()
                .collect(),
                ..read(
                    "frameworkMetadataList",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListAssessmentReports",
            OperationOverlay {
                queryable: vec![path("id")?],
                ..read(
                    "assessmentReports",
                    Identity::Key(vec![path("id")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListAssessments",
            OperationOverlay {
                queryable: vec![path("id")?],
                ..read(
                    "assessmentMetadata",
                    Identity::Key(vec![path("id")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListControlDomainInsights",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is controlDomainInsights; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists the latest analytics data for control domains across all of your active assessments. Audit Manager supports the control domains that are provided by Amazon Web Services Control Catalog. For information about how to find a…",
            ),
        ),
        (
            "ListControls",
            OperationOverlay {
                fixed: [(
                    path("controlType")?,
                    FixedValue::String("Custom".to_owned()),
                )]
                .into_iter()
                .collect(),
                ..read(
                    "controlMetadataList",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListNotifications",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is notifications; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns a list of all Audit Manager notifications.",
            ),
        ),
        (
            "RegisterAccount",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is status; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Enables Audit Manager for the specified Amazon Web Services account.",
            ),
        ),
        (
            "UpdateSettings",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is settings; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Updates Audit Manager settings for the current account.",
            ),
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
