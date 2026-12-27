use super::support::*;

plans! { part_0 {
    ("GetCollaboration", project!(
            super::regional_arn("collaboration", "arn", None)?, ["arn"],
            expand: from_binding("collaborationIdentifier", "ListCollaborations", "id")?)),
}}

plans! { part_1 {
    ("GetConfiguredTable", project!(
            super::regional_arn("configuredTable", "arn", None)?, ["arn"],
            expand: from_binding("configuredTableIdentifier", "ListConfiguredTables", "id")?)),
    ("GetMembership", project!(
            super::regional_arn("membership", "arn", None)?, ["arn"],
            expand: from_binding("membershipIdentifier", "ListMemberships", "id")?)),
    ("ListAnalysisTemplates", project!(
            super::regional_arn("analysisTemplateSummaries", "arn", Some(("nextToken", "nextToken")))?, ["arn"],
            expand: from_binding("membershipIdentifier", "ListMemberships", "id")?)),
}}

plans! { part_2 {
    arn_listing("ListCollaborations", "collaborationList", "arn", "nextToken")?,
    ("ListConfiguredAudienceModelAssociations", project!(
            super::regional_arn("configuredAudienceModelAssociationSummaries", "arn", Some(("nextToken", "nextToken")))?, ["arn", "configuredAudienceModelArn"],
            expand: from_binding("membershipIdentifier", "ListMemberships", "id")?)),
    ("ListConfiguredTableAssociations", project!(
            super::regional_arn("configuredTableAssociationSummaries", "arn", Some(("nextToken", "nextToken")))?, ["arn", "configuredTableId"],
            expand: from_binding("membershipIdentifier", "ListMemberships", "id")?)),
    ("ListConfiguredTables", project!(
            super::regional_arn("configuredTableSummaries", "arn", Some(("nextToken", "nextToken")))?, ["arn", "id"])),
    ("ListIdMappingTables", project!(
            super::regional_arn("idMappingTableSummaries", "arn", Some(("nextToken", "nextToken")))?, ["arn"],
            expand: from_binding("membershipIdentifier", "ListMemberships", "id")?)),
    ("ListIdNamespaceAssociations", project!(
            super::regional_arn("idNamespaceAssociationSummaries", "arn", Some(("nextToken", "nextToken")))?, ["arn", "inputReferenceConfig.inputReferenceArn"],
            expand: from_binding("membershipIdentifier", "ListMemberships", "id")?)),
    ("ListIntermediateTables", project!(
            super::regional_arn("intermediateTableSummaries", "arn", Some(("nextToken", "nextToken")))?, ["arn"],
            expand: from_binding("membershipIdentifier", "ListMemberships", "id")?)),
    ("ListMembers", deferred("ListCollaborations includes collaborations the caller owns, joins, or is invited to; member records expose other accounts in shared collaborations, not caller-owned resources.")),
    arn_listing("ListMemberships", "membershipSummaries", "arn", "nextToken")?,
    ("ListPrivacyBudgetTemplates", project!(
            super::regional_arn("privacyBudgetTemplateSummaries", "arn", Some(("nextToken", "nextToken")))?, ["arn"],
            expand: from_binding("membershipIdentifier", "ListMemberships", "id")?)),
}}

// Explicit review decisions; Smithy supplies diagnostic text only.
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
