use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "BatchGetCollaborationAnalysisTemplate",
            deferred_missing_binding(
                &["collaborationIdentifier", "analysisTemplateArns"],
                "Retrieves multiple analysis templates within a collaboration by their Amazon Resource Names (ARNs).",
            ),
        ),
        (
            "BatchGetSchema",
            deferred_missing_binding(
                &["collaborationIdentifier", "names"],
                "Retrieves multiple schemas by their identifiers.",
            ),
        ),
        (
            "BatchGetSchemaAnalysisRule",
            deferred_missing_binding(
                &["collaborationIdentifier", "schemaAnalysisRuleRequests"],
                "Retrieves multiple analysis rule schemas.",
            ),
        ),
        (
            "CreateAnalysisTemplate",
            deferred_missing_binding(
                &["membershipIdentifier", "name", "format", "source"],
                "Creates a new analysis template.",
            ),
        ),
        (
            "CreateCollaboration",
            deferred_missing_binding(
                &[
                    "members",
                    "name",
                    "creatorMemberAbilities",
                    "creatorDisplayName",
                    "queryLogStatus",
                ],
                "Creates a new collaboration.",
            ),
        ),
        (
            "CreateCollaborationChangeRequest",
            deferred_missing_binding(
                &["collaborationIdentifier", "changes"],
                "Creates a new change request to modify an existing collaboration. This enables post-creation modifications to collaborations through a structured API-driven approach.",
            ),
        ),
        (
            "CreateConfiguredAudienceModelAssociation",
            deferred_missing_binding(
                &[
                    "membershipIdentifier",
                    "configuredAudienceModelArn",
                    "configuredAudienceModelAssociationName",
                    "manageResourcePolicies",
                ],
                "Provides the details necessary to create a configured audience model association.",
            ),
        ),
        (
            "CreateConfiguredTable",
            deferred_missing_binding(
                &["name", "tableReference", "allowedColumns", "analysisMethod"],
                "Creates a new configured table resource.",
            ),
        ),
        (
            "CreateConfiguredTableAnalysisRule",
            deferred_missing_binding(
                &[
                    "configuredTableIdentifier",
                    "analysisRuleType",
                    "analysisRulePolicy",
                ],
                "Creates a new analysis rule for a configured table. Currently, only one analysis rule can be created for a given configured table.",
            ),
        ),
        (
            "CreateConfiguredTableAssociation",
            deferred_missing_binding(
                &[
                    "name",
                    "membershipIdentifier",
                    "configuredTableIdentifier",
                    "roleArn",
                ],
                "Creates a configured table association. A configured table association links a configured table with a collaboration.",
            ),
        ),
        (
            "CreateConfiguredTableAssociationAnalysisRule",
            deferred_missing_binding(
                &[
                    "membershipIdentifier",
                    "configuredTableAssociationIdentifier",
                    "analysisRuleType",
                    "analysisRulePolicy",
                ],
                "Creates a new analysis rule for an associated configured table.",
            ),
        ),
        (
            "CreateIdMappingTable",
            deferred_missing_binding(
                &["membershipIdentifier", "name", "inputReferenceConfig"],
                "Creates an ID mapping table.",
            ),
        ),
        (
            "CreateIdNamespaceAssociation",
            deferred_missing_binding(
                &["membershipIdentifier", "inputReferenceConfig", "name"],
                "Creates an ID namespace association.",
            ),
        ),
        (
            "CreateIntermediateTable",
            deferred_missing_binding(
                &[
                    "membershipIdentifier",
                    "name",
                    "populationAnalysisConfiguration",
                ],
                "Creates an intermediate table in a membership. The intermediate table is owned by the member with the CAN_QUERY ability. To populate the table with results, use PopulateIntermediateTable .",
            ),
        ),
        (
            "CreateIntermediateTableAnalysisRule",
            deferred_missing_binding(
                &[
                    "membershipIdentifier",
                    "intermediateTableIdentifier",
                    "analysisRuleType",
                    "analysisRulePolicy",
                ],
                "Creates an analysis rule for an intermediate table. Only the CUSTOM analysis rule type is supported. Only the intermediate table owner can call this operation.",
            ),
        ),
        (
            "CreateMembership",
            deferred_missing_binding(
                &["collaborationIdentifier", "queryLogStatus"],
                "Creates a membership for a specific collaboration identifier and joins the collaboration.",
            ),
        ),
        (
            "CreatePrivacyBudgetTemplate",
            deferred_missing_binding(
                &["membershipIdentifier", "privacyBudgetType", "parameters"],
                "Creates a privacy budget template for a specified collaboration. Each collaboration can have only one privacy budget template. If you need to change the privacy budget template, use the UpdatePrivacyBudgetTemplate operation.",
            ),
        ),
        (
            "DeleteAnalysisTemplate",
            deferred_missing_binding(
                &["membershipIdentifier", "analysisTemplateIdentifier"],
                "Deletes an analysis template.",
            ),
        ),
        (
            "DeleteCollaboration",
            deferred_missing_binding(
                &["collaborationIdentifier"],
                "Deletes a collaboration. It can only be called by the collaboration owner.",
            ),
        ),
        (
            "DeleteConfiguredAudienceModelAssociation",
            deferred_missing_binding(
                &[
                    "configuredAudienceModelAssociationIdentifier",
                    "membershipIdentifier",
                ],
                "Provides the information necessary to delete a configured audience model association.",
            ),
        ),
        (
            "DeleteConfiguredTable",
            deferred_missing_binding(
                &["configuredTableIdentifier"],
                "Deletes a configured table.",
            ),
        ),
        (
            "DeleteConfiguredTableAnalysisRule",
            deferred_missing_binding(
                &["configuredTableIdentifier", "analysisRuleType"],
                "Deletes a configured table analysis rule.",
            ),
        ),
        (
            "DeleteConfiguredTableAssociation",
            deferred_missing_binding(
                &[
                    "configuredTableAssociationIdentifier",
                    "membershipIdentifier",
                ],
                "Deletes a configured table association.",
            ),
        ),
        (
            "DeleteConfiguredTableAssociationAnalysisRule",
            deferred_missing_binding(
                &[
                    "membershipIdentifier",
                    "configuredTableAssociationIdentifier",
                    "analysisRuleType",
                ],
                "Deletes an analysis rule for a configured table association.",
            ),
        ),
        (
            "DeleteIdMappingTable",
            deferred_missing_binding(
                &["idMappingTableIdentifier", "membershipIdentifier"],
                "Deletes an ID mapping table.",
            ),
        ),
        (
            "DeleteIdNamespaceAssociation",
            deferred_missing_binding(
                &["idNamespaceAssociationIdentifier", "membershipIdentifier"],
                "Deletes an ID namespace association.",
            ),
        ),
        (
            "DeleteIntermediateTable",
            deferred_missing_binding(
                &["membershipIdentifier", "intermediateTableIdentifier"],
                "Deletes an intermediate table. The delete is idempotent. Only the intermediate table owner can call this operation.",
            ),
        ),
        (
            "DeleteIntermediateTableAnalysisRule",
            deferred_missing_binding(
                &[
                    "membershipIdentifier",
                    "intermediateTableIdentifier",
                    "analysisRuleType",
                ],
                "Deletes an analysis rule from an intermediate table. After the analysis rule is deleted, the intermediate table becomes unqueryable until a new analysis rule is attached. Only the intermediate table owner can call this operation.",
            ),
        ),
        (
            "DeleteMember",
            deferred_missing_binding(
                &["collaborationIdentifier", "accountId"],
                "Removes the specified member from a collaboration. The removed member is placed in the Removed status and can't interact with the collaboration. The removed member's data is inaccessible to active members of the collaboration.",
            ),
        ),
        (
            "DeleteMembership",
            deferred_missing_binding(
                &["membershipIdentifier"],
                "Deletes a specified membership. All resources under a membership must be deleted.",
            ),
        ),
        (
            "DeletePrivacyBudgetTemplate",
            deferred_missing_binding(
                &["membershipIdentifier", "privacyBudgetTemplateIdentifier"],
                "Deletes a privacy budget template for a specified collaboration.",
            ),
        ),
        (
            "DisallowIntermediateTable",
            deferred_missing_binding(
                &["membershipIdentifier", "intermediateTableName"],
                "Marks an intermediate table as invalid when it references the caller's base table. The data provider (base table owner) calls this operation, not the intermediate table owner. By default, the operation also marks all descendant…",
            ),
        ),
        (
            "GetAnalysisLogExport",
            deferred_missing_binding(
                &["membershipIdentifier", "analysisLogExportIdentifier"],
                "Returns information about an analysis log export, including its current status and, if the export failed, the reason for the failure. Poll this operation until the status is SUCCESS or FAILED . An export can't be canceled after…",
            ),
        ),
        (
            "GetAnalysisTemplate",
            deferred_missing_binding(
                &["membershipIdentifier", "analysisTemplateIdentifier"],
                "Retrieves an analysis template.",
            ),
        ),
        (
            "GetCollaboration",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("collaborationIdentifier")?,
                    Binding::From {
                        operation: name("ListCollaborations")?,
                        path: path("id")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("arn")?],
                ..read(
                    "collaboration",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetCollaborationAnalysisTemplate",
            deferred_missing_binding(
                &["collaborationIdentifier", "analysisTemplateArn"],
                "Retrieves an analysis template within a collaboration.",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetCollaborationChangeRequest",
            deferred_missing_binding(
                &["collaborationIdentifier", "changeRequestIdentifier"],
                "Retrieves detailed information about a specific collaboration change request.",
            ),
        ),
        (
            "GetCollaborationConfiguredAudienceModelAssociation",
            deferred_missing_binding(
                &[
                    "collaborationIdentifier",
                    "configuredAudienceModelAssociationIdentifier",
                ],
                "Retrieves a configured audience model association within a collaboration.",
            ),
        ),
        (
            "GetCollaborationIdNamespaceAssociation",
            deferred_missing_binding(
                &[
                    "collaborationIdentifier",
                    "idNamespaceAssociationIdentifier",
                ],
                "Retrieves an ID namespace association from a specific collaboration.",
            ),
        ),
        (
            "GetCollaborationPrivacyBudgetTemplate",
            deferred_missing_binding(
                &["collaborationIdentifier", "privacyBudgetTemplateIdentifier"],
                "Returns details about a specified privacy budget template.",
            ),
        ),
        (
            "GetConfiguredAudienceModelAssociation",
            deferred_missing_binding(
                &[
                    "configuredAudienceModelAssociationIdentifier",
                    "membershipIdentifier",
                ],
                "Returns information about a configured audience model association.",
            ),
        ),
        (
            "GetConfiguredTable",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("configuredTableIdentifier")?,
                    Binding::From {
                        operation: name("ListConfiguredTables")?,
                        path: path("id")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("arn")?],
                ..read(
                    "configuredTable",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetConfiguredTableAnalysisRule",
            deferred_missing_binding(
                &["configuredTableIdentifier", "analysisRuleType"],
                "Retrieves a configured table analysis rule.",
            ),
        ),
        (
            "GetConfiguredTableAssociation",
            deferred_missing_binding(
                &[
                    "configuredTableAssociationIdentifier",
                    "membershipIdentifier",
                ],
                "Retrieves a configured table association.",
            ),
        ),
        (
            "GetConfiguredTableAssociationAnalysisRule",
            deferred_missing_binding(
                &[
                    "membershipIdentifier",
                    "configuredTableAssociationIdentifier",
                    "analysisRuleType",
                ],
                "Retrieves the analysis rule for a configured table association.",
            ),
        ),
        (
            "GetIdMappingTable",
            deferred_missing_binding(
                &["idMappingTableIdentifier", "membershipIdentifier"],
                "Retrieves an ID mapping table.",
            ),
        ),
        (
            "GetIdNamespaceAssociation",
            deferred_missing_binding(
                &["idNamespaceAssociationIdentifier", "membershipIdentifier"],
                "Retrieves an ID namespace association.",
            ),
        ),
        (
            "GetIntermediateTable",
            deferred_missing_binding(
                &["intermediateTableIdentifier", "membershipIdentifier"],
                "Retrieves an intermediate table. Returns the full details of the intermediate table, including schema, table dependencies, inherited constraints, child resources, and status. Only the intermediate table owner can call this…",
            ),
        ),
        (
            "GetIntermediateTableAnalysisRule",
            deferred_missing_binding(
                &[
                    "membershipIdentifier",
                    "intermediateTableIdentifier",
                    "analysisRuleType",
                ],
                "Retrieves the analysis rule for an intermediate table.",
            ),
        ),
        (
            "GetMembership",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("membershipIdentifier")?,
                    Binding::From {
                        operation: name("ListMemberships")?,
                        path: path("id")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("arn")?],
                ..read(
                    "membership",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetPrivacyBudgetTemplate",
            deferred_missing_binding(
                &["membershipIdentifier", "privacyBudgetTemplateIdentifier"],
                "Returns details for a specified privacy budget template.",
            ),
        ),
        (
            "GetProtectedJob",
            deferred_missing_binding(
                &["membershipIdentifier", "protectedJobIdentifier"],
                "Returns job processing metadata.",
            ),
        ),
        (
            "GetProtectedQuery",
            deferred_missing_binding(
                &["membershipIdentifier", "protectedQueryIdentifier"],
                "Returns query processing metadata.",
            ),
        ),
        (
            "GetSchema",
            deferred_missing_binding(
                &["collaborationIdentifier", "name"],
                "Retrieves the schema for a relation within a collaboration.",
            ),
        ),
        (
            "GetSchemaAnalysisRule",
            deferred_missing_binding(
                &["collaborationIdentifier", "name", "type"],
                "Retrieves a schema analysis rule.",
            ),
        ),
        (
            "ListAnalysisLogExports",
            deferred_missing_binding(
                &["membershipIdentifier"],
                "Lists analysis log exports, sorted by the most recent export. Results are paginated. Use the nextToken parameter to retrieve additional results.",
            ),
        ),
        (
            "ListAnalysisTemplates",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("membershipIdentifier")?,
                    Binding::From {
                        operation: name("ListMemberships")?,
                        path: path("id")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("arn")?],
                ..read(
                    "analysisTemplateSummaries",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListCollaborationAnalysisTemplates",
            deferred(
                "ListCollaborations includes collaborations the caller owns, is active in, or was invited to; without an owner-only filter, this can inventory partner-owned analysis templates.",
            ),
        ),
        (
            "ListCollaborationChangeRequests",
            deferred_missing_binding(
                &["collaborationIdentifier"],
                "Lists all change requests for a collaboration with pagination support. Returns change requests sorted by creation time.",
            ),
        ),
        (
            "ListCollaborationConfiguredAudienceModelAssociations",
            deferred(
                "ListCollaborations includes collaborations the caller owns, is active in, or was invited to; without an owner-only filter, this can inventory partner-owned audience-model associations.",
            ),
        ),
        (
            "ListCollaborationIdNamespaceAssociations",
            deferred(
                "ListCollaborations includes collaborations the caller owns, is active in, or was invited to; without an owner-only filter, this can inventory partner-owned ID namespace associations.",
            ),
        ),
        (
            "ListCollaborationPrivacyBudgetTemplates",
            deferred(
                "ListCollaborations includes collaborations the caller owns, is active in, or was invited to; without an owner-only filter, this can inventory partner-owned privacy-budget templates.",
            ),
        ),
        (
            "ListCollaborationPrivacyBudgets",
            deferred(
                "Requires privacyBudgetType and returns current privacy-budget state; ListCollaborations includes partner-owned active or invited collaborations.",
            ),
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListCollaborations",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..read(
                    "collaborationList",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListConfiguredAudienceModelAssociations",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("membershipIdentifier")?,
                    Binding::From {
                        operation: name("ListMemberships")?,
                        path: path("id")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("arn")?, path("configuredAudienceModelArn")?],
                ..read(
                    "configuredAudienceModelAssociationSummaries",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListConfiguredTableAssociations",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("membershipIdentifier")?,
                    Binding::From {
                        operation: name("ListMemberships")?,
                        path: path("id")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("arn")?, path("configuredTableId")?],
                ..read(
                    "configuredTableAssociationSummaries",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListConfiguredTables",
            OperationOverlay {
                queryable: vec![path("arn")?, path("id")?],
                ..read(
                    "configuredTableSummaries",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListIdMappingTables",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("membershipIdentifier")?,
                    Binding::From {
                        operation: name("ListMemberships")?,
                        path: path("id")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("arn")?],
                ..read(
                    "idMappingTableSummaries",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListIdNamespaceAssociations",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("membershipIdentifier")?,
                    Binding::From {
                        operation: name("ListMemberships")?,
                        path: path("id")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![
                    path("arn")?,
                    path("inputReferenceConfig.inputReferenceArn")?,
                ],
                ..read(
                    "idNamespaceAssociationSummaries",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListIntermediateTableVersions",
            deferred_missing_binding(
                &["membershipIdentifier", "intermediateTableIdentifier"],
                "Lists the version history of an intermediate table. Each call to PopulateIntermediateTable creates a new version. We recommend using pagination to ensure that the operation returns quickly and successfully.",
            ),
        ),
        (
            "ListIntermediateTables",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("membershipIdentifier")?,
                    Binding::From {
                        operation: name("ListMemberships")?,
                        path: path("id")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("arn")?],
                ..read(
                    "intermediateTableSummaries",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListMembers",
            deferred(
                "ListCollaborations includes collaborations the caller owns, joins, or is invited to; member records expose other accounts in shared collaborations, not caller-owned resources.",
            ),
        ),
        (
            "ListMemberships",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..read(
                    "membershipSummaries",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListPrivacyBudgetTemplates",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("membershipIdentifier")?,
                    Binding::From {
                        operation: name("ListMemberships")?,
                        path: path("id")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("arn")?],
                ..read(
                    "privacyBudgetTemplateSummaries",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListPrivacyBudgets",
            deferred(
                "Requires membershipIdentifier and privacyBudgetType and returns current privacy-budget accounting state, not static account-owned resource configuration.",
            ),
        ),
        (
            "ListProtectedJobs",
            deferred_missing_binding(
                &["membershipIdentifier"],
                "Lists protected jobs, sorted by most recent job.",
            ),
        ),
        (
            "ListProtectedQueries",
            deferred_missing_binding(
                &["membershipIdentifier"],
                "Lists protected queries, sorted by the most recent query.",
            ),
        ),
        (
            "ListSchemas",
            deferred(
                "ListCollaborations includes collaborations the caller owns, joins, or is invited to; this list can expose partner-owned relation schemas without an owner-only filter.",
            ),
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["resourceArn"],
                "Lists all of the tags that have been added to a resource.",
            ),
        ),
        (
            "PopulateIdMappingTable",
            deferred_missing_binding(
                &["idMappingTableIdentifier", "membershipIdentifier"],
                "Defines the information that's necessary to populate an ID mapping table.",
            ),
        ),
        (
            "PopulateIntermediateTable",
            deferred_missing_binding(
                &["intermediateTableIdentifier", "membershipIdentifier"],
                "Runs the stored query of an intermediate table and makes the results available for querying. Each call creates a new version. Use GetProtectedQuery with the returned analysis ID to track progress. Only the intermediate table…",
            ),
        ),
        (
            "PreviewPrivacyImpact",
            deferred_missing_binding(
                &["membershipIdentifier", "parameters"],
                "An estimate of the number of aggregation functions that the member who can query can run given epsilon and noise parameters.",
            ),
        ),
        (
            "StartAnalysisLogExport",
            deferred_missing_binding(
                &[
                    "membershipIdentifier",
                    "analysisId",
                    "analysisType",
                    "resultConfiguration",
                ],
                "Starts an export of the Apache Spark logs for a protected query to an Amazon S3 bucket that you own. Use the exported logs to diagnose a query that failed or that ran more slowly than you expected. Clean Rooms exports a redacted…",
            ),
        ),
        (
            "StartProtectedJob",
            deferred_missing_binding(
                &["type", "membershipIdentifier", "jobParameters"],
                "Creates a protected job that is started by Clean Rooms.",
            ),
        ),
        (
            "StartProtectedQuery",
            deferred_missing_binding(
                &["type", "membershipIdentifier", "sqlParameters"],
                "Creates a protected query that is started by Clean Rooms.",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(&["resourceArn", "tags"], "Tags a resource."),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["resourceArn", "tagKeys"],
                "Removes a tag or list of tags from a resource.",
            ),
        ),
        (
            "UpdateAnalysisTemplate",
            deferred_missing_binding(
                &["membershipIdentifier", "analysisTemplateIdentifier"],
                "Updates the analysis template metadata.",
            ),
        ),
        (
            "UpdateCollaboration",
            deferred_missing_binding(
                &["collaborationIdentifier"],
                "Updates collaboration metadata and can only be called by the collaboration owner.",
            ),
        ),
        (
            "UpdateCollaborationChangeRequest",
            deferred_missing_binding(
                &[
                    "collaborationIdentifier",
                    "changeRequestIdentifier",
                    "action",
                ],
                "Updates an existing collaboration change request. This operation allows approval actions for pending change requests in collaborations (APPROVE, DENY, CANCEL, COMMIT). For change requests without automatic approval, a member in…",
            ),
        ),
        (
            "UpdateConfiguredAudienceModelAssociation",
            deferred_missing_binding(
                &[
                    "configuredAudienceModelAssociationIdentifier",
                    "membershipIdentifier",
                ],
                "Provides the details necessary to update a configured audience model association.",
            ),
        ),
        (
            "UpdateConfiguredTable",
            deferred_missing_binding(
                &["configuredTableIdentifier"],
                "Updates a configured table.",
            ),
        ),
        (
            "UpdateConfiguredTableAnalysisRule",
            deferred_missing_binding(
                &[
                    "configuredTableIdentifier",
                    "analysisRuleType",
                    "analysisRulePolicy",
                ],
                "Updates a configured table analysis rule.",
            ),
        ),
    ])
}

pub(super) fn part_3() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "UpdateConfiguredTableAssociation",
            deferred_missing_binding(
                &[
                    "configuredTableAssociationIdentifier",
                    "membershipIdentifier",
                ],
                "Updates a configured table association.",
            ),
        ),
        (
            "UpdateConfiguredTableAssociationAnalysisRule",
            deferred_missing_binding(
                &[
                    "membershipIdentifier",
                    "configuredTableAssociationIdentifier",
                    "analysisRuleType",
                    "analysisRulePolicy",
                ],
                "Updates the analysis rule for a configured table association.",
            ),
        ),
        (
            "UpdateIdMappingTable",
            deferred_missing_binding(
                &["idMappingTableIdentifier", "membershipIdentifier"],
                "Provides the details that are necessary to update an ID mapping table.",
            ),
        ),
        (
            "UpdateIdNamespaceAssociation",
            deferred_missing_binding(
                &["idNamespaceAssociationIdentifier", "membershipIdentifier"],
                "Provides the details that are necessary to update an ID namespace association.",
            ),
        ),
        (
            "UpdateIntermediateTable",
            deferred_missing_binding(
                &["intermediateTableIdentifier", "membershipIdentifier"],
                "Updates an intermediate table. You can update the description, KMS key ARN, and column types of existing columns. Only the intermediate table owner can call this operation.",
            ),
        ),
        (
            "UpdateIntermediateTableAnalysisRule",
            deferred_missing_binding(
                &[
                    "membershipIdentifier",
                    "intermediateTableIdentifier",
                    "analysisRuleType",
                    "analysisRulePolicy",
                ],
                "Updates the analysis rule policy for an intermediate table. Only the intermediate table owner can call this operation.",
            ),
        ),
        (
            "UpdateMembership",
            deferred_missing_binding(&["membershipIdentifier"], "Updates a membership."),
        ),
        (
            "UpdatePrivacyBudgetTemplate",
            deferred_missing_binding(
                &[
                    "membershipIdentifier",
                    "privacyBudgetTemplateIdentifier",
                    "privacyBudgetType",
                ],
                "Updates the privacy budget template for the specified collaboration.",
            ),
        ),
        (
            "UpdateProtectedJob",
            deferred_missing_binding(
                &[
                    "membershipIdentifier",
                    "protectedJobIdentifier",
                    "targetStatus",
                ],
                "Updates the processing of a currently running job.",
            ),
        ),
        (
            "UpdateProtectedQuery",
            deferred_missing_binding(
                &[
                    "membershipIdentifier",
                    "protectedQueryIdentifier",
                    "targetStatus",
                ],
                "Updates the processing of a currently running query.",
            ),
        ),
    ])
}
