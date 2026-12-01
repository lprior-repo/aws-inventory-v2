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
                ..read(
                    "collaboration",
                    Identity::Arn(path("arn")?),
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
    "ListMembers",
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
