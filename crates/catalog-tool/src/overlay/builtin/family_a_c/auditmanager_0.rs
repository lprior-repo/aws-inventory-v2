use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "AssociateAssessmentReportEvidenceFolder",
            deferred_missing_binding(
                &["assessmentId", "evidenceFolderId"],
                "Associates an evidence folder to an assessment report in an Audit Manager assessment.",
            ),
        ),
        (
            "BatchAssociateAssessmentReportEvidence",
            deferred_missing_binding(
                &["assessmentId", "evidenceFolderId", "evidenceIds"],
                "Associates a list of evidence to an assessment report in an Audit Manager assessment.",
            ),
        ),
        (
            "BatchCreateDelegationByAssessment",
            deferred_missing_binding(
                &["createDelegationRequests", "assessmentId"],
                "Creates a batch of delegations for an assessment in Audit Manager.",
            ),
        ),
        (
            "BatchDeleteDelegationByAssessment",
            deferred_missing_binding(
                &["delegationIds", "assessmentId"],
                "Deletes a batch of delegations for an assessment in Audit Manager.",
            ),
        ),
        (
            "BatchDisassociateAssessmentReportEvidence",
            deferred_missing_binding(
                &["assessmentId", "evidenceFolderId", "evidenceIds"],
                "Disassociates a list of evidence from an assessment report in Audit Manager.",
            ),
        ),
        (
            "BatchImportEvidenceToAssessmentControl",
            deferred_missing_binding(
                &[
                    "assessmentId",
                    "controlSetId",
                    "controlId",
                    "manualEvidence",
                ],
                "Adds one or more pieces of evidence to a control in an Audit Manager assessment. You can import manual evidence from any S3 bucket by specifying the S3 URI of the object. You can also upload a file from your browser, or enter…",
            ),
        ),
        (
            "CreateAssessment",
            deferred_missing_binding(
                &[
                    "name",
                    "assessmentReportsDestination",
                    "scope",
                    "roles",
                    "frameworkId",
                ],
                "Creates an assessment in Audit Manager.",
            ),
        ),
        (
            "CreateAssessmentFramework",
            deferred_missing_binding(
                &["name", "controlSets"],
                "Creates a custom framework in Audit Manager.",
            ),
        ),
        (
            "CreateAssessmentReport",
            deferred_missing_binding(
                &["name", "assessmentId"],
                "Creates an assessment report for the specified assessment.",
            ),
        ),
        (
            "CreateControl",
            deferred_missing_binding(
                &["name", "controlMappingSources"],
                "Creates a new custom control in Audit Manager.",
            ),
        ),
        (
            "DeleteAssessment",
            deferred_missing_binding(&["assessmentId"], "Deletes an assessment in Audit Manager."),
        ),
        (
            "DeleteAssessmentFramework",
            deferred_missing_binding(
                &["frameworkId"],
                "Deletes a custom framework in Audit Manager.",
            ),
        ),
        (
            "DeleteAssessmentFrameworkShare",
            deferred_missing_binding(
                &["requestId", "requestType"],
                "Deletes a share request for a custom framework in Audit Manager.",
            ),
        ),
        (
            "DeleteAssessmentReport",
            deferred_missing_binding(
                &["assessmentId", "assessmentReportId"],
                "Deletes an assessment report in Audit Manager. When you run the DeleteAssessmentReport operation, Audit Manager attempts to delete the following data: The specified assessment report that’s stored in your S3 bucket The associated…",
            ),
        ),
        (
            "DeleteControl",
            deferred_missing_binding(
                &["controlId"],
                "Deletes a custom control in Audit Manager. When you invoke this operation, the custom control is deleted from any frameworks or assessments that it’s currently part of. As a result, Audit Manager will stop collecting evidence for…",
            ),
        ),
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
            "DisassociateAssessmentReportEvidenceFolder",
            deferred_missing_binding(
                &["assessmentId", "evidenceFolderId"],
                "Disassociates an evidence folder from the specified assessment report in Audit Manager.",
            ),
        ),
        (
            "GetAccountStatus",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is status; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Gets the registration status of an account in Audit Manager.",
            ),
        ),
        (
            "GetAssessment",
            deferred_missing_binding(
                &["assessmentId"],
                "Gets information about a specified assessment.",
            ),
        ),
        (
            "GetAssessmentFramework",
            deferred_missing_binding(
                &["frameworkId"],
                "Gets information about a specified framework.",
            ),
        ),
        (
            "GetAssessmentReportUrl",
            deferred_missing_binding(
                &["assessmentReportId", "assessmentId"],
                "Gets the URL of an assessment report in Audit Manager.",
            ),
        ),
        (
            "GetChangeLogs",
            deferred_missing_binding(
                &["assessmentId"],
                "Gets a list of changelogs from Audit Manager.",
            ),
        ),
        (
            "GetControl",
            deferred_missing_binding(
                &["controlId"],
                "Gets information about a specified control.",
            ),
        ),
        (
            "GetDelegations",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is delegations; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Gets a list of delegations from an audit owner to a delegate.",
            ),
        ),
        (
            "GetEvidence",
            deferred_missing_binding(
                &[
                    "assessmentId",
                    "controlSetId",
                    "evidenceFolderId",
                    "evidenceId",
                ],
                "Gets information about a specified evidence item.",
            ),
        ),
        (
            "GetEvidenceByEvidenceFolder",
            deferred_missing_binding(
                &["assessmentId", "controlSetId", "evidenceFolderId"],
                "Gets all evidence from a specified evidence folder in Audit Manager.",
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
            "GetEvidenceFolder",
            deferred_missing_binding(
                &["assessmentId", "controlSetId", "evidenceFolderId"],
                "Gets an evidence folder from a specified assessment in Audit Manager.",
            ),
        ),
        (
            "GetEvidenceFoldersByAssessment",
            deferred_missing_binding(
                &["assessmentId"],
                "Gets the evidence folders from a specified assessment in Audit Manager.",
            ),
        ),
        (
            "GetEvidenceFoldersByAssessmentControl",
            deferred_missing_binding(
                &["assessmentId", "controlSetId", "controlId"],
                "Gets a list of evidence folders that are associated with a specified control in an Audit Manager assessment.",
            ),
        ),
        (
            "GetInsights",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is insights; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Gets the latest analytics data for all your current active assessments.",
            ),
        ),
        (
            "GetInsightsByAssessment",
            deferred_missing_binding(
                &["assessmentId"],
                "Gets the latest analytics data for a specific active assessment.",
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
            "GetSettings",
            deferred_missing_binding(
                &["attribute"],
                "Gets the settings for a specified Amazon Web Services account.",
            ),
        ),
        (
            "ListAssessmentControlInsightsByControlDomain",
            deferred_missing_binding(
                &["controlDomainId", "assessmentId"],
                "Lists the latest analytics data for controls within a specific control domain and a specific active assessment. Control insights are listed only if the control belongs to the control domain and assessment that was specified.…",
            ),
        ),
        (
            "ListAssessmentFrameworkShareRequests",
            deferred_missing_binding(
                &["requestType"],
                "Returns a list of sent or received share requests for custom frameworks in Audit Manager.",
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
            "ListControlDomainInsightsByAssessment",
            deferred_missing_binding(
                &["assessmentId"],
                "Lists analytics data for control domains within a specified active assessment. Audit Manager supports the control domains that are provided by Amazon Web Services Control Catalog. For information about how to find a list of…",
            ),
        ),
        (
            "ListControlInsightsByControlDomain",
            deferred_missing_binding(
                &["controlDomainId"],
                "Lists the latest analytics data for controls within a specific control domain across all active assessments. Control insights are listed only if the control belongs to the control domain that was specified and the control…",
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
            "ListKeywordsForDataSource",
            deferred_missing_binding(
                &["source"],
                "Returns a list of keywords that are pre-mapped to the specified control data source.",
            ),
        ),
        (
            "ListNotifications",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is notifications; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns a list of all Audit Manager notifications.",
            ),
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["resourceArn"],
                "Returns a list of tags for the specified resource in Audit Manager.",
            ),
        ),
        (
            "RegisterAccount",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is status; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Enables Audit Manager for the specified Amazon Web Services account.",
            ),
        ),
        (
            "RegisterOrganizationAdminAccount",
            deferred_missing_binding(
                &["adminAccountId"],
                "Enables an Amazon Web Services account within the organization as the delegated administrator for Audit Manager.",
            ),
        ),
        (
            "StartAssessmentFrameworkShare",
            deferred_missing_binding(
                &["frameworkId", "destinationAccount", "destinationRegion"],
                "Creates a share request for a custom framework in Audit Manager. The share request specifies a recipient and notifies them that a custom framework is available. Recipients have 120 days to accept or decline the request. If no…",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["resourceArn", "tags"],
                "Tags the specified resource in Audit Manager.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["resourceArn", "tagKeys"],
                "Removes a tag from a resource in Audit Manager.",
            ),
        ),
        (
            "UpdateAssessment",
            deferred_missing_binding(
                &["assessmentId", "scope"],
                "Edits an Audit Manager assessment.",
            ),
        ),
        (
            "UpdateAssessmentControl",
            deferred_missing_binding(
                &["assessmentId", "controlSetId", "controlId"],
                "Updates a control within an assessment in Audit Manager.",
            ),
        ),
        (
            "UpdateAssessmentControlSetStatus",
            deferred_missing_binding(
                &["assessmentId", "controlSetId", "status", "comment"],
                "Updates the status of a control set in an Audit Manager assessment.",
            ),
        ),
        (
            "UpdateAssessmentFramework",
            deferred_missing_binding(
                &["frameworkId", "name", "controlSets"],
                "Updates a custom framework in Audit Manager.",
            ),
        ),
        (
            "UpdateAssessmentFrameworkShare",
            deferred_missing_binding(
                &["requestId", "requestType", "action"],
                "Updates a share request for a custom framework in Audit Manager.",
            ),
        ),
        (
            "UpdateAssessmentStatus",
            deferred_missing_binding(
                &["assessmentId", "status"],
                "Updates the status of an assessment in Audit Manager.",
            ),
        ),
        (
            "UpdateControl",
            deferred_missing_binding(
                &["controlId", "name", "controlMappingSources"],
                "Updates a custom control in Audit Manager.",
            ),
        ),
        (
            "UpdateSettings",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is settings; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Updates Audit Manager settings for the current account.",
            ),
        ),
        (
            "ValidateAssessmentReportIntegrity",
            deferred_missing_binding(
                &["s3RelativePath"],
                "Validates the integrity of an assessment report in Audit Manager.",
            ),
        ),
    ])
}
