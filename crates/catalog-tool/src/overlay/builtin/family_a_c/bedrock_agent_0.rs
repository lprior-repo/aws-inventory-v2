service_policy! { "bedrock-agent";
    calls plans [
        ("GetAgent", denied(DenyReason::Content)),
        ("GetFlow", denied(DenyReason::Content)),
        ("GetKnowledgeBase", key_query_cursor("knowledgeBase", &["knowledgeBaseId"], Paginator::None, &["knowledgeBaseId"], &key_query_options(None, &Some(("knowledgeBaseId", "ListKnowledgeBases", "knowledgeBaseId"))))?),
        ("GetPrompt", denied(DenyReason::Content)),
        ("ListAgentActionGroups", project!(
                read("actionGroupSummaries", correlated(&["agentId", "agentVersion"], &["actionGroupId"])?, Scope::Region, same_token("nextToken")?)?, ["actionGroupId"],
                expand: bindings_with_context(&[("agentVersion", "ListAgentVersions", "agentVersion")], &[("agentId", "ListAgentVersions", "agentId")])?)),
        ("ListAgentAliases", expanded_correlated("agentAliasSummaries", ("agentId", "ListAgents", "agentId"), "agentAliasId", &["agentAliasId"], same_token("nextToken")?)?),
        ("ListAgentCollaborators", project!(
                read("agentCollaboratorSummaries", correlated(&["agentId", "agentVersion"], &["collaboratorId"])?, Scope::Region, same_token("nextToken")?)?, ["collaboratorId"],
                exclude: paths(&["agentCollaboratorSummaries.collaborationInstruction"])?,
                expand: bindings_with_context(&[("agentVersion", "ListAgentVersions", "agentVersion")], &[("agentId", "ListAgentVersions", "agentId")])?)),
        ("ListAgentKnowledgeBases", project!(
                read("agentKnowledgeBaseSummaries", correlated(&["agentId", "agentVersion"], &["knowledgeBaseId"])?, Scope::Region, same_token("nextToken")?)?, ["knowledgeBaseId"],
                expand: bindings_with_context(&[("agentVersion", "ListAgentVersions", "agentVersion")], &[("agentId", "ListAgentVersions", "agentId")])?)),
        key_listing("ListAgents", "agentSummaries", "agentId", "nextToken")?,
        ("ListAgentVersions", project!(
                read("agentVersionSummaries", correlated(&["agentId"], &["agentVersion"])?, Scope::Region, same_token("nextToken")?)?, ["agentVersion"],
                expand: from_binding("agentId", "ListAgents", "agentId")?)),
        ("ListDataSources", project!(
                read("dataSourceSummaries", Identity::Key(vec![path("knowledgeBaseId")?, path("dataSourceId")?]), Scope::Region, same_token("nextToken")?)?, ["knowledgeBaseId", "dataSourceId"],
                expand: from_binding("knowledgeBaseId", "ListKnowledgeBases", "knowledgeBaseId")?)),
        ("ListFlowAliases", arn_expanded("flowAliasSummaries", "arn", &NEXT_TOKEN, &["id"], ("flowIdentifier", "ListFlows", "arn"))?),
        arn_listing("ListFlows", "flowSummaries", "arn", "nextToken")?,
        key_listing("ListKnowledgeBases", "knowledgeBaseSummaries", "knowledgeBaseId", "nextToken")?,
        arn_listing("ListPrompts", "promptSummaries", "arn", "nextToken")?,
        arn_listing("ListRetrievalInstructions", "retrievalInstructionSummaries", "retrievalInstructionArn", "nextToken")?,
        ("ListVpcConfigurations", project!(
                read("items", correlated(&["knowledgeBaseId"], &["vpcConfigurationId"])?, Scope::Region, same_token("nextToken")?)?, ["vpcConfigurationId", "vpcId", "name"],
                expand: from_binding("knowledgeBaseId", "ListKnowledgeBases", "knowledgeBaseId")?)),
    ]
    review {
        "AssociateAgentKnowledgeBase" => Requires(&["agentId", "agentVersion", "knowledgeBaseId", "description"], "Associates a knowledge base with an agent. If a knowledge base is associated and its indexState is set to Enabled , the agent queries the knowledge base for information to augment its response to the user."),
        "CreatePrompt" => Requires(&["name"], "Creates a prompt in your prompt library that you can add to a flow. For more information, see Prompt management in Amazon Bedrock , Create a prompt using Prompt management and Prompt flows in Amazon Bedrock in the Amazon Bedrock…"),
        "CreateVpcConfiguration" => Requires(&["knowledgeBaseId", "vpcId", "subnetIds", "resourceTarget", "port", "protocol", "resolutionMode"], "Creates a VPC configuration that lets a knowledge base connect to a resource in your private VPC. This operation is asynchronous: it returns a vpcConfigurationId with status CREATING . Poll GetVpcConfiguration until the status…"),
        "DeleteVpcConfiguration" => Requires(&["knowledgeBaseId", "vpcConfigurationId"], "Deletes a VPC configuration. This operation is asynchronous: it returns status DELETING . Poll GetVpcConfiguration until it returns a ResourceNotFoundException , indicating the configuration is deleted. Delete requests are…"),
        "GetResourcePolicy" => Requires(&["resourceArn"], "Retrieves the resource policy associated with a knowledge base."),
        "ListTagsForResource" => Requires(&["resourceArn"], "List all the tags for the resource you specify."),
        "PutResourcePolicy" => Requires(&["resourceArn", "policy"], "Associates a resource policy with a knowledge base. A resource policy allows other AWS accounts to access the knowledge base. For more information, see Cross-account access for knowledge bases ."),
        "UpdateDataSource" => Requires(&["knowledgeBaseId", "dataSourceId", "name", "dataSourceConfiguration"], "Updates the configurations for a data source connector. You can't change the chunkingConfiguration after you create the data source connector. Specify the existing chunkingConfiguration ."),
    }
    model [
        AssociateAgentCollaborator, CreateAgent, CreateAgentActionGroup, CreateAgentAlias,
        CreateDataSource, CreateFlow, CreateFlowAlias, CreateFlowVersion, CreateKnowledgeBase,
        CreatePromptVersion, CreateRetrievalInstruction, CreateRetrievalInstructionVersion, DeleteAgent,
        DeleteAgentActionGroup, DeleteAgentAlias, DeleteAgentVersion, DeleteDataSource, DeleteFlow,
        DeleteFlowAlias, DeleteFlowVersion, DeleteKnowledgeBase, DeleteKnowledgeBaseDocuments,
        DeletePrompt, DeleteResourcePolicy, DeleteRetrievalInstruction, DisassociateAgentCollaborator,
        DisassociateAgentKnowledgeBase, GetAgentActionGroup, GetAgentAlias, GetAgentCollaborator,
        GetAgentKnowledgeBase, GetAgentVersion, GetDataSource, GetFlowAlias, GetFlowVersion,
        GetIngestionJob, GetKnowledgeBaseDocuments, GetRetrievalInstruction, GetVpcConfiguration,
        IngestKnowledgeBaseDocuments, ListFlowVersions, ListIngestionJobs,
        ListKnowledgeBaseDocuments, ListRetrievalInstructionVersions, PrepareAgent, PrepareFlow,
        StartIngestionJob, StopIngestionJob, TagResource, UntagResource, UpdateAgent,
        UpdateAgentActionGroup, UpdateAgentAlias, UpdateAgentCollaborator, UpdateAgentKnowledgeBase,
        UpdateFlow, UpdateFlowAlias, UpdateKnowledgeBase, UpdatePrompt, UpdateRetrievalInstruction,
        ValidateFlowDefinition,
    ]
}
