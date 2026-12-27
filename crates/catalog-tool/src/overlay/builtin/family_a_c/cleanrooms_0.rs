use super::support::*;

plans! { part_0 {
    ("GetCollaboration", arn_expanded("collaboration", "arn", None, &["arn"], ("collaborationIdentifier", "ListCollaborations", "id"))?),
}}

plans! { part_1 {
    ("GetConfiguredTable", arn_expanded("configuredTable", "arn", None, &["arn"], ("configuredTableIdentifier", "ListConfiguredTables", "id"))?),
    ("GetMembership", arn_expanded("membership", "arn", None, &["arn"], ("membershipIdentifier", "ListMemberships", "id"))?),
    ("ListAnalysisTemplates", arn_expanded("analysisTemplateSummaries", "arn", NEXT_TOKEN, &["arn"], ("membershipIdentifier", "ListMemberships", "id"))?),
}}

plans! { part_2 {
    arn_listing("ListCollaborations", "collaborationList", "arn", "nextToken")?,
    ("ListConfiguredAudienceModelAssociations", arn_expanded("configuredAudienceModelAssociationSummaries", "arn", NEXT_TOKEN, &["arn", "configuredAudienceModelArn"], ("membershipIdentifier", "ListMemberships", "id"))?),
    ("ListConfiguredTableAssociations", arn_expanded("configuredTableAssociationSummaries", "arn", NEXT_TOKEN, &["arn", "configuredTableId"], ("membershipIdentifier", "ListMemberships", "id"))?),
    ("ListConfiguredTables", arn_query("configuredTableSummaries", "arn", NEXT_TOKEN, &["arn", "id"])?),
    ("ListIdMappingTables", arn_expanded("idMappingTableSummaries", "arn", NEXT_TOKEN, &["arn"], ("membershipIdentifier", "ListMemberships", "id"))?),
    ("ListIdNamespaceAssociations", arn_expanded("idNamespaceAssociationSummaries", "arn", NEXT_TOKEN, &["arn", "inputReferenceConfig.inputReferenceArn"], ("membershipIdentifier", "ListMemberships", "id"))?),
    ("ListIntermediateTables", arn_expanded("intermediateTableSummaries", "arn", NEXT_TOKEN, &["arn"], ("membershipIdentifier", "ListMemberships", "id"))?),
    ("ListMembers", deferred("ListCollaborations includes collaborations the caller owns, joins, or is invited to; member records expose other accounts in shared collaborations, not caller-owned resources.")),
    arn_listing("ListMemberships", "membershipSummaries", "arn", "nextToken")?,
    ("ListPrivacyBudgetTemplates", arn_expanded("privacyBudgetTemplateSummaries", "arn", NEXT_TOKEN, &["arn"], ("membershipIdentifier", "ListMemberships", "id"))?),
}}

model_deferrals! { pub(super),
    BatchGetCollaborationAnalysisTemplate, BatchGetSchema, BatchGetSchemaAnalysisRule,
    CreateAnalysisTemplate, CreateCollaboration, CreateCollaborationChangeRequest,
    CreateConfiguredAudienceModelAssociation, CreateConfiguredTable,
    CreateConfiguredTableAnalysisRule, CreateConfiguredTableAssociation,
    CreateConfiguredTableAssociationAnalysisRule, CreateIdMappingTable,
    CreateIdNamespaceAssociation, CreateIntermediateTableAnalysisRule, CreateMembership,
    CreatePrivacyBudgetTemplate, DeleteAnalysisTemplate, DeleteCollaboration,
    DeleteConfiguredAudienceModelAssociation, DeleteConfiguredTable,
    DeleteConfiguredTableAnalysisRule, DeleteConfiguredTableAssociation,
    DeleteConfiguredTableAssociationAnalysisRule, DeleteIdMappingTable,
    DeleteIdNamespaceAssociation, DeleteIntermediateTable, DeleteIntermediateTableAnalysisRule,
    DeleteMember, DeleteMembership, DeletePrivacyBudgetTemplate, DisallowIntermediateTable,
    GetAnalysisTemplate, GetCollaborationAnalysisTemplate, GetCollaborationChangeRequest,
    GetCollaborationConfiguredAudienceModelAssociation, GetCollaborationIdNamespaceAssociation,
    GetCollaborationPrivacyBudgetTemplate, GetConfiguredAudienceModelAssociation,
    GetConfiguredTableAnalysisRule, GetConfiguredTableAssociation,
    GetConfiguredTableAssociationAnalysisRule, GetIdMappingTable, GetIdNamespaceAssociation,
    GetIntermediateTable, GetIntermediateTableAnalysisRule, GetPrivacyBudgetTemplate,
    GetProtectedJob, GetProtectedQuery, GetSchema, GetSchemaAnalysisRule, ListAnalysisLogExports,
    ListCollaborationAnalysisTemplates, ListCollaborationChangeRequests,
    ListCollaborationConfiguredAudienceModelAssociations, ListCollaborationIdNamespaceAssociations,
    ListCollaborationPrivacyBudgetTemplates, ListCollaborationPrivacyBudgets,
    ListIntermediateTableVersions, ListPrivacyBudgets, ListProtectedJobs, ListProtectedQueries,
    ListSchemas, ListTagsForResource, PopulateIdMappingTable, PopulateIntermediateTable,
    PreviewPrivacyImpact, StartAnalysisLogExport, StartProtectedJob, StartProtectedQuery,
    TagResource, UntagResource, UpdateAnalysisTemplate, UpdateCollaboration,
    UpdateCollaborationChangeRequest, UpdateConfiguredAudienceModelAssociation,
    UpdateConfiguredTable, UpdateConfiguredTableAnalysisRule, UpdateConfiguredTableAssociation,
    UpdateConfiguredTableAssociationAnalysisRule, UpdateIdMappingTable,
    UpdateIdNamespaceAssociation, UpdateIntermediateTable, UpdateIntermediateTableAnalysisRule,
    UpdateMembership, UpdatePrivacyBudgetTemplate, UpdateProtectedJob, UpdateProtectedQuery,
}

reviewed_deferrals! {
    "CreateIntermediateTable" => Requires(&["membershipIdentifier", "name", "populationAnalysisConfiguration"], "Creates an intermediate table in a membership. The intermediate table is owned by the member with the CAN_QUERY ability. To populate the table with results, use PopulateIntermediateTable ."),
    "GetAnalysisLogExport" => Requires(&["membershipIdentifier", "analysisLogExportIdentifier"], "Returns information about an analysis log export, including its current status and, if the export failed, the reason for the failure. Poll this operation until the status is SUCCESS or FAILED . An export can't be canceled after…"),
}
