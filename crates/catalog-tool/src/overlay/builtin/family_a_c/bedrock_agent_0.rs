use super::support::*;
use crate::overlay::IdentityField;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "AssociateAgentKnowledgeBase",
            deferred_missing_binding(
                &["agentId", "agentVersion", "knowledgeBaseId", "description"],
                "Associates a knowledge base with an agent. If a knowledge base is associated and its indexState is set to Enabled , the agent queries the knowledge base for information to augment its response to the user.",
            ),
        ),
        (
            "CreatePrompt",
            deferred_missing_binding(
                &["name"],
                "Creates a prompt in your prompt library that you can add to a flow. For more information, see Prompt management in Amazon Bedrock , Create a prompt using Prompt management and Prompt flows in Amazon Bedrock in the Amazon Bedrock…",
            ),
        ),
        (
            "CreateVpcConfiguration",
            deferred_missing_binding(
                &[
                    "knowledgeBaseId",
                    "vpcId",
                    "subnetIds",
                    "resourceTarget",
                    "port",
                    "protocol",
                    "resolutionMode",
                ],
                "Creates a VPC configuration that lets a knowledge base connect to a resource in your private VPC. This operation is asynchronous: it returns a vpcConfigurationId with status CREATING . Poll GetVpcConfiguration until the status…",
            ),
        ),
        (
            "DeleteVpcConfiguration",
            deferred_missing_binding(
                &["knowledgeBaseId", "vpcConfigurationId"],
                "Deletes a VPC configuration. This operation is asynchronous: it returns status DELETING . Poll GetVpcConfiguration until it returns a ResourceNotFoundException , indicating the configuration is deleted. Delete requests are…",
            ),
        ),
        ("GetAgent", denied(DenyReason::Content)),
        ("GetFlow", denied(DenyReason::Content)),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetKnowledgeBase",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("knowledgeBaseId")?,
                    Binding::From {
                        operation: name("ListKnowledgeBases")?,
                        path: path("knowledgeBaseId")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("knowledgeBaseId")?],
                ..read(
                    "knowledgeBase",
                    Identity::Key(vec![path("knowledgeBaseId")?]),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        ("GetPrompt", denied(DenyReason::Content)),
        (
            "GetResourcePolicy",
            deferred_missing_binding(
                &["resourceArn"],
                "Retrieves the resource policy associated with a knowledge base.",
            ),
        ),
        (
            "ListAgentActionGroups",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("agentId")?,
                    Binding::From {
                        operation: name("ListAgents")?,
                        path: path("agentId")?,
                    },
                )]
                .into_iter()
                .collect(),
                fixed: [(path("agentVersion")?, FixedValue::String("DRAFT".into()))]
                    .into_iter()
                    .collect(),
                queryable: vec![path("actionGroupId")?],
                ..read(
                    "actionGroupSummaries",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(path("agentId")?),
                        IdentityField::Selected(path("actionGroupId")?),
                    ]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListAgentAliases",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("agentId")?,
                    Binding::From {
                        operation: name("ListAgents")?,
                        path: path("agentId")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("agentAliasId")?],
                ..read(
                    "agentAliasSummaries",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(path("agentId")?),
                        IdentityField::Selected(path("agentAliasId")?),
                    ]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListAgentCollaborators",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("agentId")?,
                    Binding::From {
                        operation: name("ListAgents")?,
                        path: path("agentId")?,
                    },
                )]
                .into_iter()
                .collect(),
                fixed: [(path("agentVersion")?, FixedValue::String("DRAFT".into()))]
                    .into_iter()
                    .collect(),
                exclude_response_members: vec![path(
                    "agentCollaboratorSummaries.collaborationInstruction",
                )?],
                queryable: vec![path("collaboratorId")?],
                ..read(
                    "agentCollaboratorSummaries",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(path("agentId")?),
                        IdentityField::Selected(path("collaboratorId")?),
                    ]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListAgentKnowledgeBases",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("agentId")?,
                    Binding::From {
                        operation: name("ListAgents")?,
                        path: path("agentId")?,
                    },
                )]
                .into_iter()
                .collect(),
                fixed: [(path("agentVersion")?, FixedValue::String("DRAFT".into()))]
                    .into_iter()
                    .collect(),
                queryable: vec![path("knowledgeBaseId")?],
                ..read(
                    "agentKnowledgeBaseSummaries",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(path("agentId")?),
                        IdentityField::Selected(path("knowledgeBaseId")?),
                    ]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListAgents",
            OperationOverlay {
                queryable: vec![path("agentId")?],
                ..read(
                    "agentSummaries",
                    Identity::Key(vec![path("agentId")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListDataSources",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("knowledgeBaseId")?,
                    Binding::From {
                        operation: name("ListKnowledgeBases")?,
                        path: path("knowledgeBaseId")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("knowledgeBaseId")?, path("dataSourceId")?],
                ..read(
                    "dataSourceSummaries",
                    Identity::Key(vec![path("knowledgeBaseId")?, path("dataSourceId")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListFlowAliases",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("flowIdentifier")?,
                    Binding::From {
                        operation: name("ListFlows")?,
                        path: path("arn")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("id")?],
                ..read(
                    "flowAliasSummaries",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListFlows",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..read(
                    "flowSummaries",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListKnowledgeBases",
            OperationOverlay {
                queryable: vec![path("knowledgeBaseId")?],
                ..read(
                    "knowledgeBaseSummaries",
                    Identity::Key(vec![path("knowledgeBaseId")?]),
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
            "ListPrompts",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..read(
                    "promptSummaries",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListRetrievalInstructions",
            OperationOverlay {
                queryable: vec![path("retrievalInstructionArn")?],
                ..read(
                    "retrievalInstructionSummaries",
                    Identity::Arn(path("retrievalInstructionArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["resourceArn"],
                "List all the tags for the resource you specify.",
            ),
        ),
        (
            "ListVpcConfigurations",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("knowledgeBaseId")?,
                    Binding::From {
                        operation: name("ListKnowledgeBases")?,
                        path: path("knowledgeBaseId")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("vpcConfigurationId")?, path("vpcId")?, path("name")?],
                ..read(
                    "items",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(path("knowledgeBaseId")?),
                        IdentityField::Selected(path("vpcConfigurationId")?),
                    ]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "PutResourcePolicy",
            deferred_missing_binding(
                &["resourceArn", "policy"],
                "Associates a resource policy with a knowledge base. A resource policy allows other AWS accounts to access the knowledge base. For more information, see Cross-account access for knowledge bases .",
            ),
        ),
        (
            "UpdateDataSource",
            deferred_missing_binding(
                &[
                    "knowledgeBaseId",
                    "dataSourceId",
                    "name",
                    "dataSourceConfiguration",
                ],
                "Updates the configurations for a data source connector. You can't change the chunkingConfiguration after you create the data source connector. Specify the existing chunkingConfiguration .",
            ),
        ),
    ])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AssociateAgentCollaborator",
    "CreateAgent",
    "CreateAgentActionGroup",
    "CreateAgentAlias",
    "CreateDataSource",
    "CreateFlow",
    "CreateFlowAlias",
    "CreateFlowVersion",
    "CreateKnowledgeBase",
    "CreatePromptVersion",
    "CreateRetrievalInstruction",
    "CreateRetrievalInstructionVersion",
    "DeleteAgent",
    "DeleteAgentActionGroup",
    "DeleteAgentAlias",
    "DeleteAgentVersion",
    "DeleteDataSource",
    "DeleteFlow",
    "DeleteFlowAlias",
    "DeleteFlowVersion",
    "DeleteKnowledgeBase",
    "DeleteKnowledgeBaseDocuments",
    "DeletePrompt",
    "DeleteResourcePolicy",
    "DeleteRetrievalInstruction",
    "DisassociateAgentCollaborator",
    "DisassociateAgentKnowledgeBase",
    "GetAgentActionGroup",
    "GetAgentAlias",
    "GetAgentCollaborator",
    "GetAgentKnowledgeBase",
    "GetAgentVersion",
    "GetDataSource",
    "GetFlowAlias",
    "GetFlowVersion",
    "GetIngestionJob",
    "GetKnowledgeBaseDocuments",
    "GetResourcePolicy",
    "GetRetrievalInstruction",
    "GetVpcConfiguration",
    "IngestKnowledgeBaseDocuments",
    "ListAgentCollaborators",
    "ListAgentVersions",
    "ListFlowAliases",
    "ListFlowVersions",
    "ListIngestionJobs",
    "ListKnowledgeBaseDocuments",
    "ListRetrievalInstructionVersions",
    "ListTagsForResource",
    "PrepareAgent",
    "PrepareFlow",
    "StartIngestionJob",
    "StopIngestionJob",
    "TagResource",
    "UntagResource",
    "UpdateAgent",
    "UpdateAgentActionGroup",
    "UpdateAgentAlias",
    "UpdateAgentCollaborator",
    "UpdateAgentKnowledgeBase",
    "UpdateFlow",
    "UpdateFlowAlias",
    "UpdateKnowledgeBase",
    "UpdatePrompt",
    "UpdateRetrievalInstruction",
    "ValidateFlowDefinition",
];
