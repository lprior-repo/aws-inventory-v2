use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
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
            "GetAnalysisLogExport",
            deferred_missing_binding(
                &["membershipIdentifier", "analysisLogExportIdentifier"],
                "Returns information about an analysis log export, including its current status and, if the export failed, the reason for the failure. Poll this operation until the status is SUCCESS or FAILED . An export can't be canceled after…",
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
                ..super::regional_arn("collaboration", "arn", None)?
            },
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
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
                ..super::regional_arn("configuredTable", "arn", None)?
            },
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
                ..super::regional_arn("membership", "arn", None)?
            },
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
                ..super::regional_arn(
                    "analysisTemplateSummaries",
                    "arn",
                    Some(("nextToken", "nextToken")),
                )?
            },
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListCollaborations",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..super::regional_arn("collaborationList", "arn", Some(("nextToken", "nextToken")))?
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
                ..super::regional_arn(
                    "configuredAudienceModelAssociationSummaries",
                    "arn",
                    Some(("nextToken", "nextToken")),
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
                ..super::regional_arn(
                    "configuredTableAssociationSummaries",
                    "arn",
                    Some(("nextToken", "nextToken")),
                )?
            },
        ),
        (
            "ListConfiguredTables",
            OperationOverlay {
                queryable: vec![path("arn")?, path("id")?],
                ..super::regional_arn(
                    "configuredTableSummaries",
                    "arn",
                    Some(("nextToken", "nextToken")),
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
                ..super::regional_arn(
                    "idMappingTableSummaries",
                    "arn",
                    Some(("nextToken", "nextToken")),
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
                ..super::regional_arn(
                    "idNamespaceAssociationSummaries",
                    "arn",
                    Some(("nextToken", "nextToken")),
                )?
            },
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
                ..super::regional_arn(
                    "intermediateTableSummaries",
                    "arn",
                    Some(("nextToken", "nextToken")),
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
                ..super::regional_arn(
                    "membershipSummaries",
                    "arn",
                    Some(("nextToken", "nextToken")),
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
                ..super::regional_arn(
                    "privacyBudgetTemplateSummaries",
                    "arn",
                    Some(("nextToken", "nextToken")),
                )?
            },
        ),
    ])
}

pub(super) fn part_3() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "BatchGetCollaborationAnalysisTemplate",
    "BatchGetSchema",
    "BatchGetSchemaAnalysisRule",
    "CreateAnalysisTemplate",
    "CreateCollaboration",
    "CreateCollaborationChangeRequest",
    "CreateConfiguredAudienceModelAssociation",
    "CreateConfiguredTable",
    "CreateConfiguredTableAnalysisRule",
    "CreateConfiguredTableAssociation",
    "CreateConfiguredTableAssociationAnalysisRule",
    "CreateIdMappingTable",
    "CreateIdNamespaceAssociation",
    "CreateIntermediateTableAnalysisRule",
    "CreateMembership",
    "CreatePrivacyBudgetTemplate",
    "DeleteAnalysisTemplate",
    "DeleteCollaboration",
    "DeleteConfiguredAudienceModelAssociation",
    "DeleteConfiguredTable",
    "DeleteConfiguredTableAnalysisRule",
    "DeleteConfiguredTableAssociation",
    "DeleteConfiguredTableAssociationAnalysisRule",
    "DeleteIdMappingTable",
    "DeleteIdNamespaceAssociation",
    "DeleteIntermediateTable",
    "DeleteIntermediateTableAnalysisRule",
    "DeleteMember",
    "DeleteMembership",
    "DeletePrivacyBudgetTemplate",
    "DisallowIntermediateTable",
    "GetAnalysisTemplate",
    "GetCollaborationAnalysisTemplate",
    "GetCollaborationChangeRequest",
    "GetCollaborationConfiguredAudienceModelAssociation",
    "GetCollaborationIdNamespaceAssociation",
    "GetCollaborationPrivacyBudgetTemplate",
    "GetConfiguredAudienceModelAssociation",
    "GetConfiguredTableAnalysisRule",
    "GetConfiguredTableAssociation",
    "GetConfiguredTableAssociationAnalysisRule",
    "GetIdMappingTable",
    "GetIdNamespaceAssociation",
    "GetIntermediateTable",
    "GetIntermediateTableAnalysisRule",
    "GetPrivacyBudgetTemplate",
    "GetProtectedJob",
    "GetProtectedQuery",
    "GetSchema",
    "GetSchemaAnalysisRule",
    "ListAnalysisLogExports",
    "ListCollaborationAnalysisTemplates",
    "ListCollaborationChangeRequests",
    "ListCollaborationConfiguredAudienceModelAssociations",
    "ListCollaborationIdNamespaceAssociations",
    "ListCollaborationPrivacyBudgetTemplates",
    "ListCollaborationPrivacyBudgets",
    "ListIntermediateTableVersions",
    "ListPrivacyBudgets",
    "ListProtectedJobs",
    "ListProtectedQueries",
    "ListSchemas",
    "ListTagsForResource",
    "PopulateIdMappingTable",
    "PopulateIntermediateTable",
    "PreviewPrivacyImpact",
    "StartAnalysisLogExport",
    "StartProtectedJob",
    "StartProtectedQuery",
    "TagResource",
    "UntagResource",
    "UpdateAnalysisTemplate",
    "UpdateCollaboration",
    "UpdateCollaborationChangeRequest",
    "UpdateConfiguredAudienceModelAssociation",
    "UpdateConfiguredTable",
    "UpdateConfiguredTableAnalysisRule",
    "UpdateConfiguredTableAssociation",
    "UpdateConfiguredTableAssociationAnalysisRule",
    "UpdateIdMappingTable",
    "UpdateIdNamespaceAssociation",
    "UpdateIntermediateTable",
    "UpdateIntermediateTableAnalysisRule",
    "UpdateMembership",
    "UpdatePrivacyBudgetTemplate",
    "UpdateProtectedJob",
    "UpdateProtectedQuery",
];
