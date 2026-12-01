use super::support::*;
use crate::overlay::IdentityField;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "AssociateAgentCollaborator",
            deferred_missing_binding(
                &[
                    "agentId",
                    "agentVersion",
                    "agentDescriptor",
                    "collaboratorName",
                    "collaborationInstruction",
                ],
                "Makes an agent a collaborator for another agent.",
            ),
        ),
        (
            "AssociateAgentKnowledgeBase",
            deferred_missing_binding(
                &["agentId", "agentVersion", "knowledgeBaseId", "description"],
                "Associates a knowledge base with an agent. If a knowledge base is associated and its indexState is set to Enabled , the agent queries the knowledge base for information to augment its response to the user.",
            ),
        ),
        (
            "CreateAgent",
            deferred_missing_binding(
                &["agentName"],
                "Amazon Bedrock Agents (now Amazon Bedrock Agents Classic) is no longer open to new customers. For capabilities similar to Bedrock Agents Classic, explore Amazon Bedrock AgentCore. Existing customers can continue to use the…",
            ),
        ),
        (
            "CreateAgentActionGroup",
            deferred_missing_binding(
                &["agentId", "agentVersion", "actionGroupName"],
                "Creates an action group for an agent. An action group represents the actions that an agent can carry out for the customer by defining the APIs that an agent can call and the logic for calling them. To allow your agent to request…",
            ),
        ),
        (
            "CreateAgentAlias",
            deferred_missing_binding(
                &["agentId", "agentAliasName"],
                "Creates an alias of an agent that can be used to deploy the agent.",
            ),
        ),
        (
            "CreateDataSource",
            deferred_missing_binding(
                &["knowledgeBaseId", "name", "dataSourceConfiguration"],
                "Connects a knowledge base to a data source. You specify the configuration for the specific data source service in the dataSourceConfiguration field. You can't change the chunkingConfiguration after you create the data source…",
            ),
        ),
        (
            "CreateFlow",
            deferred_missing_binding(
                &["name", "executionRoleArn"],
                "Creates a prompt flow that you can use to send an input through various steps to yield an output. Configure nodes, each of which corresponds to a step of the flow, and create connections between the nodes to create paths to…",
            ),
        ),
        (
            "CreateFlowAlias",
            deferred_missing_binding(
                &["name", "routingConfiguration", "flowIdentifier"],
                "Creates an alias of a flow for deployment. For more information, see Deploy a flow in Amazon Bedrock in the Amazon Bedrock User Guide.",
            ),
        ),
        (
            "CreateFlowVersion",
            deferred_missing_binding(
                &["flowIdentifier"],
                "Creates a version of the flow that you can deploy. For more information, see Deploy a flow in Amazon Bedrock in the Amazon Bedrock User Guide.",
            ),
        ),
        (
            "CreateKnowledgeBase",
            deferred_missing_binding(
                &["name", "roleArn", "knowledgeBaseConfiguration"],
                "Creates a knowledge base. A knowledge base contains your data sources so that Large Language Models (LLMs) can use your data. To create a knowledge base, you must first set up your data sources and configure a supported vector…",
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
            "CreatePromptVersion",
            deferred_missing_binding(
                &["promptIdentifier"],
                "Creates a static snapshot of your prompt that can be deployed to production. For more information, see Deploy prompts using Prompt management by creating versions in the Amazon Bedrock User Guide.",
            ),
        ),
        (
            "CreateRetrievalInstruction",
            deferred_missing_binding(
                &["name", "instruction"],
                "Creates a new retrieval instruction. The retrieval instruction is usable once its status becomes ACTIVE. Use GetRetrievalInstruction to check whether it is ready.",
            ),
        ),
        (
            "CreateRetrievalInstructionVersion",
            deferred_missing_binding(
                &["retrievalInstructionId"],
                "Creates an immutable numbered version from the retrieval instruction's current reviewed content. The service creates the version synchronously. The service numbers versions from 1 and assigns them in order, never reusing a number.",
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
            "DeleteAgent",
            deferred_missing_binding(&["agentId"], "Deletes an agent."),
        ),
        (
            "DeleteAgentActionGroup",
            deferred_missing_binding(
                &["agentId", "agentVersion", "actionGroupId"],
                "Deletes an action group in an agent.",
            ),
        ),
        (
            "DeleteAgentAlias",
            deferred_missing_binding(
                &["agentId", "agentAliasId"],
                "Deletes an alias of an agent.",
            ),
        ),
        (
            "DeleteAgentVersion",
            deferred_missing_binding(
                &["agentId", "agentVersion"],
                "Deletes a version of an agent.",
            ),
        ),
        (
            "DeleteDataSource",
            deferred_missing_binding(
                &["knowledgeBaseId", "dataSourceId"],
                "Deletes a data source from a knowledge base.",
            ),
        ),
        (
            "DeleteFlow",
            deferred_missing_binding(&["flowIdentifier"], "Deletes a flow."),
        ),
        (
            "DeleteFlowAlias",
            deferred_missing_binding(
                &["flowIdentifier", "aliasIdentifier"],
                "Deletes an alias of a flow.",
            ),
        ),
        (
            "DeleteFlowVersion",
            deferred_missing_binding(
                &["flowIdentifier", "flowVersion"],
                "Deletes a version of a flow.",
            ),
        ),
        (
            "DeleteKnowledgeBase",
            deferred_missing_binding(
                &["knowledgeBaseId"],
                "Deletes a knowledge base. Before deleting a knowledge base, you should disassociate the knowledge base from any agents that it is associated with by making a DisassociateAgentKnowledgeBase request.",
            ),
        ),
        (
            "DeleteKnowledgeBaseDocuments",
            deferred_missing_binding(
                &["knowledgeBaseId", "dataSourceId", "documentIdentifiers"],
                "Deletes documents from a data source and syncs the changes to the knowledge base that is connected to it. For more information, see Ingest changes directly into a knowledge base in the Amazon Bedrock User Guide.",
            ),
        ),
        (
            "DeletePrompt",
            deferred_missing_binding(
                &["promptIdentifier"],
                "Deletes a prompt or a version of it, depending on whether you include the promptVersion field or not. For more information, see Delete prompts from the Prompt management tool and Delete a version of a prompt from the Prompt…",
            ),
        ),
        (
            "DeleteResourcePolicy",
            deferred_missing_binding(
                &["resourceArn"],
                "Removes the resource policy associated with a knowledge base. After deletion, other AWS accounts can no longer access the knowledge base using cross-account permissions.",
            ),
        ),
        (
            "DeleteRetrievalInstruction",
            deferred_missing_binding(
                &["retrievalInstructionId"],
                "Deletes a retrieval instruction or a single version of it. Omit retrievalInstructionVersion to delete the retrieval instruction itself; the service rejects that request with ConflictException while the retrieval instruction has…",
            ),
        ),
        (
            "DeleteVpcConfiguration",
            deferred_missing_binding(
                &["knowledgeBaseId", "vpcConfigurationId"],
                "Deletes a VPC configuration. This operation is asynchronous: it returns status DELETING . Poll GetVpcConfiguration until it returns a ResourceNotFoundException , indicating the configuration is deleted. Delete requests are…",
            ),
        ),
        (
            "DisassociateAgentCollaborator",
            deferred_missing_binding(
                &["agentId", "agentVersion", "collaboratorId"],
                "Disassociates an agent collaborator.",
            ),
        ),
        (
            "DisassociateAgentKnowledgeBase",
            deferred_missing_binding(
                &["agentId", "agentVersion", "knowledgeBaseId"],
                "Disassociates a knowledge base from an agent.",
            ),
        ),
        ("GetAgent", denied(DenyReason::Content)),
        (
            "GetAgentActionGroup",
            deferred_missing_binding(
                &["agentId", "agentVersion", "actionGroupId"],
                "Gets information about an action group for an agent.",
            ),
        ),
        (
            "GetAgentAlias",
            deferred_missing_binding(
                &["agentId", "agentAliasId"],
                "Gets information about an alias of an agent.",
            ),
        ),
        (
            "GetAgentCollaborator",
            deferred_missing_binding(
                &["agentId", "agentVersion", "collaboratorId"],
                "Retrieves information about an agent's collaborator.",
            ),
        ),
        (
            "GetAgentKnowledgeBase",
            deferred_missing_binding(
                &["agentId", "agentVersion", "knowledgeBaseId"],
                "Gets information about a knowledge base associated with an agent.",
            ),
        ),
        (
            "GetAgentVersion",
            deferred_missing_binding(
                &["agentId", "agentVersion"],
                "Gets details about a version of an agent.",
            ),
        ),
        (
            "GetDataSource",
            deferred_missing_binding(
                &["knowledgeBaseId", "dataSourceId"],
                "Gets information about a data source.",
            ),
        ),
        ("GetFlow", denied(DenyReason::Content)),
        (
            "GetFlowAlias",
            deferred_missing_binding(
                &["flowIdentifier", "aliasIdentifier"],
                "Retrieves information about a flow. For more information, see Deploy a flow in Amazon Bedrock in the Amazon Bedrock User Guide.",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetFlowVersion",
            deferred_missing_binding(
                &["flowIdentifier", "flowVersion"],
                "Retrieves information about a version of a flow. For more information, see Deploy a flow in Amazon Bedrock in the Amazon Bedrock User Guide.",
            ),
        ),
        (
            "GetIngestionJob",
            deferred_missing_binding(
                &["knowledgeBaseId", "dataSourceId", "ingestionJobId"],
                "Gets information about a data ingestion job. Data sources are ingested into your knowledge base so that Large Language Models (LLMs) can use your data.",
            ),
        ),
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
        (
            "GetKnowledgeBaseDocuments",
            deferred_missing_binding(
                &["knowledgeBaseId", "dataSourceId", "documentIdentifiers"],
                "Retrieves specific documents from a data source that is connected to a knowledge base. For more information, see Ingest changes directly into a knowledge base in the Amazon Bedrock User Guide.",
            ),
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
            "GetRetrievalInstruction",
            deferred_missing_binding(
                &["retrievalInstructionId"],
                "Gets a retrieval instruction. Also used to poll the terminal reporting of an asynchronous create or update.",
            ),
        ),
        (
            "GetVpcConfiguration",
            deferred_missing_binding(
                &["knowledgeBaseId", "vpcConfigurationId"],
                "Returns the details and current status of a single VPC configuration. Use this operation to poll for the outcome of an asynchronous create or delete.",
            ),
        ),
        (
            "IngestKnowledgeBaseDocuments",
            deferred_missing_binding(
                &["knowledgeBaseId", "dataSourceId", "documents"],
                "Ingests documents directly into the knowledge base that is connected to the data source. The dataSourceType specified in the content for each document must match the type of the data source that you specify in the header. For…",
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
            "ListAgentVersions",
            deferred(
                "Lists immutable agent version history, including versioned instructions and configuration, rather than current agent inventory.",
            ),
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
            "ListFlowVersions",
            deferred(
                "Lists immutable flow version history rather than the current flow configuration inventory.",
            ),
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
            "ListIngestionJobs",
            deferred_missing_binding(
                &["knowledgeBaseId", "dataSourceId"],
                "Lists the data ingestion jobs for a data source. The list also includes information about each job.",
            ),
        ),
        (
            "ListKnowledgeBaseDocuments",
            deferred_missing_binding(
                &["knowledgeBaseId", "dataSourceId"],
                "Retrieves all the documents contained in a data source that is connected to a knowledge base. For more information, see Ingest changes directly into a knowledge base in the Amazon Bedrock User Guide.",
            ),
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
            "ListRetrievalInstructionVersions",
            deferred_missing_binding(
                &["retrievalInstructionId"],
                "Lists the numbered versions of a retrieval instruction, newest first. DRAFT is not listed; read it with GetRetrievalInstruction without retrievalInstructionVersion. Results are paginated. Use the nextToken parameter to retrieve…",
            ),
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
            "PrepareAgent",
            deferred_missing_binding(
                &["agentId"],
                "Creates a DRAFT version of the agent that can be used for internal testing.",
            ),
        ),
        (
            "PrepareFlow",
            deferred_missing_binding(
                &["flowIdentifier"],
                "Prepares the DRAFT version of a flow so that it can be invoked. For more information, see Test a flow in Amazon Bedrock in the Amazon Bedrock User Guide.",
            ),
        ),
        (
            "PutResourcePolicy",
            deferred_missing_binding(
                &["resourceArn", "policy"],
                "Associates a resource policy with a knowledge base. A resource policy allows other AWS accounts to access the knowledge base. For more information, see Cross-account access for knowledge bases .",
            ),
        ),
        (
            "StartIngestionJob",
            deferred_missing_binding(
                &["knowledgeBaseId", "dataSourceId"],
                "Begins a data ingestion job. Data sources are ingested into your knowledge base so that Large Language Models (LLMs) can use your data.",
            ),
        ),
        (
            "StopIngestionJob",
            deferred_missing_binding(
                &["knowledgeBaseId", "dataSourceId", "ingestionJobId"],
                "Stops a currently running data ingestion job. You can send a StartIngestionJob request again to ingest the rest of your data when you are ready.",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["resourceArn", "tags"],
                "Associate tags with a resource. For more information, see Tagging resources in the Amazon Bedrock User Guide.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(&["resourceArn", "tagKeys"], "Remove tags from a resource."),
        ),
        (
            "UpdateAgent",
            deferred_missing_binding(
                &[
                    "agentId",
                    "agentName",
                    "foundationModel",
                    "agentResourceRoleArn",
                ],
                "Updates the configuration of an agent.",
            ),
        ),
        (
            "UpdateAgentActionGroup",
            deferred_missing_binding(
                &[
                    "agentId",
                    "agentVersion",
                    "actionGroupId",
                    "actionGroupName",
                ],
                "Updates the configuration for an action group for an agent.",
            ),
        ),
        (
            "UpdateAgentAlias",
            deferred_missing_binding(
                &["agentId", "agentAliasId", "agentAliasName"],
                "Updates configurations for an alias of an agent.",
            ),
        ),
        (
            "UpdateAgentCollaborator",
            deferred_missing_binding(
                &[
                    "agentId",
                    "agentVersion",
                    "collaboratorId",
                    "agentDescriptor",
                    "collaboratorName",
                    "collaborationInstruction",
                ],
                "Updates an agent's collaborator.",
            ),
        ),
        (
            "UpdateAgentKnowledgeBase",
            deferred_missing_binding(
                &["agentId", "agentVersion", "knowledgeBaseId"],
                "Updates the configuration for a knowledge base that has been associated with an agent.",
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
        (
            "UpdateFlow",
            deferred_missing_binding(
                &["name", "executionRoleArn", "flowIdentifier"],
                "Modifies a flow. Include both fields that you want to keep and fields that you want to change. For more information, see How it works and Create a flow in Amazon Bedrock in the Amazon Bedrock User Guide.",
            ),
        ),
        (
            "UpdateFlowAlias",
            deferred_missing_binding(
                &[
                    "name",
                    "routingConfiguration",
                    "flowIdentifier",
                    "aliasIdentifier",
                ],
                "Modifies the alias of a flow. Include both fields that you want to keep and ones that you want to change. For more information, see Deploy a flow in Amazon Bedrock in the Amazon Bedrock User Guide.",
            ),
        ),
        (
            "UpdateKnowledgeBase",
            deferred_missing_binding(
                &[
                    "knowledgeBaseId",
                    "name",
                    "roleArn",
                    "knowledgeBaseConfiguration",
                ],
                "Updates the configuration of a knowledge base with the fields that you specify. Because all fields will be overwritten, you must include the same values for fields that you want to keep the same. You can change the following…",
            ),
        ),
        (
            "UpdatePrompt",
            deferred_missing_binding(
                &["name", "promptIdentifier"],
                "Modifies a prompt in your prompt library. Include both fields that you want to keep and fields that you want to replace. For more information, see Prompt management in Amazon Bedrock and Edit prompts in your prompt library in the…",
            ),
        ),
        (
            "UpdateRetrievalInstruction",
            deferred_missing_binding(
                &["retrievalInstructionId", "instruction"],
                "Updates the content of a retrieval instruction. The update is processed asynchronously; the stored content is a candidate until content review passes, and the served content does not change while the update is in flight. The…",
            ),
        ),
        (
            "ValidateFlowDefinition",
            deferred_missing_binding(&["definition"], "Validates the definition of a flow."),
        ),
    ])
}
