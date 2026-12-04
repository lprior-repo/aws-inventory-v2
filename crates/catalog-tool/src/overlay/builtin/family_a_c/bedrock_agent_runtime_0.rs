use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "AgenticRetrieveStream",
            &["messages", "retrievers", "agenticRetrieveConfiguration"],
            "Retrieves information from one or more knowledge bases using an agentic approach. Agentic retrieval uses a foundation model to intelligently decompose complex queries into sub-queries and iteratively retrieve relevant information…",
        ),
        reviewed_missing_binding(
            "CheckIngestedDocumentAcl",
            &[
                "knowledgeBaseId",
                "dataSourceId",
                "documentId",
                "userContext",
            ],
            "Checks whether a user has access to a specific document by verifying against the ingested access control list (ACL) in a knowledge base. Use this operation to validate that document-level access control is working as expected…",
        ),
        reviewed_missing_binding(
            "CreateInvocation",
            &["sessionIdentifier"],
            "Creates a new invocation within a session. An invocation groups the related invocation steps that store the content from a conversation. For more information about sessions, see Store and retrieve conversation history and context…",
        ),
        (
            "CreateSession",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is sessionId, sessionArn, sessionStatus, createdAt; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Creates a session to temporarily store conversations for generative AI (GenAI) applications built with open-source frameworks such as LangGraph and LlamaIndex. Sessions enable you to save the state of conversations at…",
            ),
        ),
        reviewed_missing_binding(
            "DeleteAgentMemory",
            &["agentId", "agentAliasId"],
            "Deletes memory from the specified memory identifier.",
        ),
        reviewed_missing_binding(
            "DeleteSession",
            &["sessionIdentifier"],
            "Deletes a session that you ended. You can't delete a session with an ACTIVE status. To delete an active session, you must first end it with the EndSession API operation. For more information about sessions, see Store and retrieve…",
        ),
        reviewed_missing_binding(
            "EndSession",
            &["sessionIdentifier"],
            "Ends the session. After you end a session, you can still access its content but you can’t add to it. To delete the session and it's content, you use the DeleteSession API operation. For more information about sessions, see Store…",
        ),
        reviewed_missing_binding(
            "GenerateQuery",
            &["queryGenerationInput", "transformationConfiguration"],
            "Generates an SQL query from a natural language query. For more information, see Generate a query for structured data in the Amazon Bedrock User Guide.",
        ),
        reviewed_missing_binding(
            "GetAgentMemory",
            &["agentId", "agentAliasId", "memoryType", "memoryId"],
            "Gets the sessions stored in the memory of the agent.",
        ),
        reviewed_missing_binding(
            "GetDocumentContent",
            &["knowledgeBaseId", "dataSourceId", "documentId"],
            "Retrieves the content of an ingested document from a knowledge base, or of an image embedded in the document. Returns a pre-signed URL for downloading the content. Use this operation to display the source of a Retrieve result.",
        ),
        reviewed_missing_binding(
            "GetExecutionFlowSnapshot",
            &[
                "flowIdentifier",
                "flowAliasIdentifier",
                "executionIdentifier",
            ],
            "Retrieves the flow definition snapshot used for a flow execution. The snapshot represents the flow metadata and definition as it existed at the time the execution was started. Note that even if the flow is edited after an…",
        ),
        reviewed_missing_binding(
            "GetFlowExecution",
            &[
                "flowIdentifier",
                "flowAliasIdentifier",
                "executionIdentifier",
            ],
            "Retrieves details about a specific flow execution, including its status, start and end times, and any errors that occurred during execution.",
        ),
        reviewed_missing_binding(
            "GetIngestedDocumentAcl",
            &["knowledgeBaseId", "dataSourceId", "documentId"],
            "Retrieves the ingested access control list (ACL) for a specific document in a knowledge base. Use this operation to inspect the allow and deny lists that were ingested for a document to troubleshoot access control issues. To use…",
        ),
        reviewed_missing_binding(
            "GetInvocationStep",
            &[
                "invocationIdentifier",
                "invocationStepId",
                "sessionIdentifier",
            ],
            "Retrieves the details of a specific invocation step within an invocation in a session. For more information about sessions, see Store and retrieve conversation history and context with Amazon Bedrock sessions .",
        ),
        reviewed_missing_binding(
            "GetSession",
            &["sessionIdentifier"],
            "Retrieves details about a specific session. For more information about sessions, see Store and retrieve conversation history and context with Amazon Bedrock sessions .",
        ),
        reviewed_missing_binding(
            "InvokeAgent",
            &["agentId", "agentAliasId", "sessionId"],
            "Amazon Bedrock Agents (now Amazon Bedrock Agents Classic) is no longer open to new customers. For capabilities similar to Bedrock Agents Classic, explore Amazon Bedrock AgentCore. Existing customers can continue to use the…",
        ),
        reviewed_missing_binding(
            "InvokeFlow",
            &["flowIdentifier", "flowAliasIdentifier", "inputs"],
            "Invokes an alias of a flow to run the inputs that you specify and return the output of each node as a stream. If there's an error, the error is returned. For more information, see Test a flow in Amazon Bedrock in the Amazon…",
        ),
        reviewed_missing_binding(
            "InvokeInlineAgent",
            &["foundationModel", "instruction", "sessionId"],
            "Invokes an inline Amazon Bedrock agent using the configurations you provide with the request. Specify the following fields for security purposes. (Optional) customerEncryptionKeyArn – The Amazon Resource Name (ARN) of a KMS key…",
        ),
        ("ListFlowExecutionEvents", denied(DenyReason::Content)),
        reviewed_missing_binding(
            "ListFlowExecutions",
            &["flowIdentifier"],
            "Lists all executions of a flow. Results can be paginated and include summary information about each execution, such as status, start and end times, and the execution's Amazon Resource Name (ARN). Flow executions is in preview…",
        ),
        reviewed_missing_binding(
            "ListInvocationSteps",
            &["sessionIdentifier"],
            "Lists all invocation steps associated with a session and optionally, an invocation within the session. For more information about sessions, see Store and retrieve conversation history and context with Amazon Bedrock sessions .",
        ),
        reviewed_missing_binding(
            "ListInvocations",
            &["sessionIdentifier"],
            "Lists all invocations associated with a specific session. For more information about sessions, see Store and retrieve conversation history and context with Amazon Bedrock sessions .",
        ),
        (
            "ListSessions",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is sessionSummaries; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists all sessions in your Amazon Web Services account. For more information about sessions, see Store and retrieve conversation history and context with Amazon Bedrock sessions .",
            ),
        ),
        reviewed_missing_binding(
            "ListTagsForResource",
            &["resourceArn"],
            "List all the tags for the resource you specify.",
        ),
        reviewed_missing_binding(
            "OptimizePrompt",
            &["input", "targetModelId"],
            "Optimizes a prompt for the task that you specify. For more information, see Optimize a prompt in the Amazon Bedrock User Guide .",
        ),
        reviewed_missing_binding(
            "PutInvocationStep",
            &[
                "sessionIdentifier",
                "invocationIdentifier",
                "invocationStepTime",
                "payload",
            ],
            "Add an invocation step to an invocation in a session. An invocation step stores fine-grained state checkpoints, including text and images, for each interaction. For more information about sessions, see Store and retrieve…",
        ),
        reviewed_missing_binding(
            "Rerank",
            &["queries", "sources", "rerankingConfiguration"],
            "Reranks the relevance of sources based on queries. For more information, see Improve the relevance of query responses with a reranker model .",
        ),
        reviewed_missing_binding(
            "Retrieve",
            &["knowledgeBaseId", "retrievalQuery"],
            "Queries a knowledge base and retrieves information from it.",
        ),
        reviewed_missing_binding(
            "RetrieveAndGenerate",
            &["input"],
            "Queries a knowledge base and generates responses based on the retrieved results and using the specified foundation model or inference profile . The response only cites sources that are relevant to the query. This API cannot be…",
        ),
        reviewed_missing_binding(
            "RetrieveAndGenerateStream",
            &["input"],
            "Queries a knowledge base and generates responses based on the retrieved results, with output in streaming format. This API cannot be used with managed knowledge bases. Use AgenticRetrieveStream or Retrieve with managed knowledge…",
        ),
        reviewed_missing_binding(
            "StartFlowExecution",
            &["flowIdentifier", "flowAliasIdentifier", "inputs"],
            "Starts an execution of an Amazon Bedrock flow. Unlike flows that run until completion or time out after five minutes, flow executions let you run flows asynchronously for longer durations. Flow executions also yield control so…",
        ),
        reviewed_missing_binding(
            "StopFlowExecution",
            &[
                "flowIdentifier",
                "flowAliasIdentifier",
                "executionIdentifier",
            ],
            "Stops an Amazon Bedrock flow's execution. This operation prevents further processing of the flow and changes the execution status to Aborted .",
        ),
        reviewed_missing_binding(
            "TagResource",
            &["resourceArn", "tags"],
            "Associate tags with a resource. For more information, see Tagging resources in the Amazon Bedrock User Guide.",
        ),
        (
            "UntagResource",
            deferred_missing_binding(&["resourceArn", "tagKeys"], "Remove tags from a resource."),
        ),
        reviewed_missing_binding(
            "UpdateSession",
            &["sessionIdentifier"],
            "Updates the metadata or encryption settings of a session. For more information about sessions, see Store and retrieve conversation history and context with Amazon Bedrock sessions .",
        ),
    ])
}
