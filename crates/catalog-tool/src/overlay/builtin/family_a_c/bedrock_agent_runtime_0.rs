use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "AgenticRetrieveStream",
            deferred_missing_binding(
                &["messages", "retrievers", "agenticRetrieveConfiguration"],
                "Retrieves information from one or more knowledge bases using an agentic approach. Agentic retrieval uses a foundation model to intelligently decompose complex queries into sub-queries and iteratively retrieve relevant information…",
            ),
        ),
        (
            "CheckIngestedDocumentAcl",
            deferred_missing_binding(
                &[
                    "knowledgeBaseId",
                    "dataSourceId",
                    "documentId",
                    "userContext",
                ],
                "Checks whether a user has access to a specific document by verifying against the ingested access control list (ACL) in a knowledge base. Use this operation to validate that document-level access control is working as expected…",
            ),
        ),
        (
            "CreateInvocation",
            deferred_missing_binding(
                &["sessionIdentifier"],
                "Creates a new invocation within a session. An invocation groups the related invocation steps that store the content from a conversation. For more information about sessions, see Store and retrieve conversation history and context…",
            ),
        ),
        (
            "CreateSession",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is sessionId, sessionArn, sessionStatus, createdAt; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Creates a session to temporarily store conversations for generative AI (GenAI) applications built with open-source frameworks such as LangGraph and LlamaIndex. Sessions enable you to save the state of conversations at…",
            ),
        ),
        (
            "DeleteAgentMemory",
            deferred_missing_binding(
                &["agentId", "agentAliasId"],
                "Deletes memory from the specified memory identifier.",
            ),
        ),
        (
            "DeleteSession",
            deferred_missing_binding(
                &["sessionIdentifier"],
                "Deletes a session that you ended. You can't delete a session with an ACTIVE status. To delete an active session, you must first end it with the EndSession API operation. For more information about sessions, see Store and retrieve…",
            ),
        ),
        (
            "EndSession",
            deferred_missing_binding(
                &["sessionIdentifier"],
                "Ends the session. After you end a session, you can still access its content but you can’t add to it. To delete the session and it's content, you use the DeleteSession API operation. For more information about sessions, see Store…",
            ),
        ),
        (
            "GenerateQuery",
            deferred_missing_binding(
                &["queryGenerationInput", "transformationConfiguration"],
                "Generates an SQL query from a natural language query. For more information, see Generate a query for structured data in the Amazon Bedrock User Guide.",
            ),
        ),
        (
            "GetAgentMemory",
            deferred_missing_binding(
                &["agentId", "agentAliasId", "memoryType", "memoryId"],
                "Gets the sessions stored in the memory of the agent.",
            ),
        ),
        (
            "GetDocumentContent",
            deferred_missing_binding(
                &["knowledgeBaseId", "dataSourceId", "documentId"],
                "Retrieves the content of an ingested document from a knowledge base, or of an image embedded in the document. Returns a pre-signed URL for downloading the content. Use this operation to display the source of a Retrieve result.",
            ),
        ),
        (
            "GetExecutionFlowSnapshot",
            deferred_missing_binding(
                &[
                    "flowIdentifier",
                    "flowAliasIdentifier",
                    "executionIdentifier",
                ],
                "Retrieves the flow definition snapshot used for a flow execution. The snapshot represents the flow metadata and definition as it existed at the time the execution was started. Note that even if the flow is edited after an…",
            ),
        ),
        (
            "GetFlowExecution",
            deferred_missing_binding(
                &[
                    "flowIdentifier",
                    "flowAliasIdentifier",
                    "executionIdentifier",
                ],
                "Retrieves details about a specific flow execution, including its status, start and end times, and any errors that occurred during execution.",
            ),
        ),
        (
            "GetIngestedDocumentAcl",
            deferred_missing_binding(
                &["knowledgeBaseId", "dataSourceId", "documentId"],
                "Retrieves the ingested access control list (ACL) for a specific document in a knowledge base. Use this operation to inspect the allow and deny lists that were ingested for a document to troubleshoot access control issues. To use…",
            ),
        ),
        (
            "GetInvocationStep",
            deferred_missing_binding(
                &[
                    "invocationIdentifier",
                    "invocationStepId",
                    "sessionIdentifier",
                ],
                "Retrieves the details of a specific invocation step within an invocation in a session. For more information about sessions, see Store and retrieve conversation history and context with Amazon Bedrock sessions .",
            ),
        ),
        (
            "GetSession",
            deferred_missing_binding(
                &["sessionIdentifier"],
                "Retrieves details about a specific session. For more information about sessions, see Store and retrieve conversation history and context with Amazon Bedrock sessions .",
            ),
        ),
        (
            "InvokeAgent",
            deferred_missing_binding(
                &["agentId", "agentAliasId", "sessionId"],
                "Amazon Bedrock Agents (now Amazon Bedrock Agents Classic) is no longer open to new customers. For capabilities similar to Bedrock Agents Classic, explore Amazon Bedrock AgentCore. Existing customers can continue to use the…",
            ),
        ),
        (
            "InvokeFlow",
            deferred_missing_binding(
                &["flowIdentifier", "flowAliasIdentifier", "inputs"],
                "Invokes an alias of a flow to run the inputs that you specify and return the output of each node as a stream. If there's an error, the error is returned. For more information, see Test a flow in Amazon Bedrock in the Amazon…",
            ),
        ),
        (
            "InvokeInlineAgent",
            deferred_missing_binding(
                &["foundationModel", "instruction", "sessionId"],
                "Invokes an inline Amazon Bedrock agent using the configurations you provide with the request. Specify the following fields for security purposes. (Optional) customerEncryptionKeyArn – The Amazon Resource Name (ARN) of a KMS key…",
            ),
        ),
        ("ListFlowExecutionEvents", denied(DenyReason::Content)),
        (
            "ListFlowExecutions",
            deferred_missing_binding(
                &["flowIdentifier"],
                "Lists all executions of a flow. Results can be paginated and include summary information about each execution, such as status, start and end times, and the execution's Amazon Resource Name (ARN). Flow executions is in preview…",
            ),
        ),
        (
            "ListInvocationSteps",
            deferred_missing_binding(
                &["sessionIdentifier"],
                "Lists all invocation steps associated with a session and optionally, an invocation within the session. For more information about sessions, see Store and retrieve conversation history and context with Amazon Bedrock sessions .",
            ),
        ),
        (
            "ListInvocations",
            deferred_missing_binding(
                &["sessionIdentifier"],
                "Lists all invocations associated with a specific session. For more information about sessions, see Store and retrieve conversation history and context with Amazon Bedrock sessions .",
            ),
        ),
        (
            "ListSessions",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is sessionSummaries; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists all sessions in your Amazon Web Services account. For more information about sessions, see Store and retrieve conversation history and context with Amazon Bedrock sessions .",
            ),
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["resourceArn"],
                "List all the tags for the resource you specify.",
            ),
        ),
        (
            "OptimizePrompt",
            deferred_missing_binding(
                &["input", "targetModelId"],
                "Optimizes a prompt for the task that you specify. For more information, see Optimize a prompt in the Amazon Bedrock User Guide .",
            ),
        ),
        (
            "PutInvocationStep",
            deferred_missing_binding(
                &[
                    "sessionIdentifier",
                    "invocationIdentifier",
                    "invocationStepTime",
                    "payload",
                ],
                "Add an invocation step to an invocation in a session. An invocation step stores fine-grained state checkpoints, including text and images, for each interaction. For more information about sessions, see Store and retrieve…",
            ),
        ),
        (
            "Rerank",
            deferred_missing_binding(
                &["queries", "sources", "rerankingConfiguration"],
                "Reranks the relevance of sources based on queries. For more information, see Improve the relevance of query responses with a reranker model .",
            ),
        ),
        (
            "Retrieve",
            deferred_missing_binding(
                &["knowledgeBaseId", "retrievalQuery"],
                "Queries a knowledge base and retrieves information from it.",
            ),
        ),
        (
            "RetrieveAndGenerate",
            deferred_missing_binding(
                &["input"],
                "Queries a knowledge base and generates responses based on the retrieved results and using the specified foundation model or inference profile . The response only cites sources that are relevant to the query. This API cannot be…",
            ),
        ),
        (
            "RetrieveAndGenerateStream",
            deferred_missing_binding(
                &["input"],
                "Queries a knowledge base and generates responses based on the retrieved results, with output in streaming format. This API cannot be used with managed knowledge bases. Use AgenticRetrieveStream or Retrieve with managed knowledge…",
            ),
        ),
        (
            "StartFlowExecution",
            deferred_missing_binding(
                &["flowIdentifier", "flowAliasIdentifier", "inputs"],
                "Starts an execution of an Amazon Bedrock flow. Unlike flows that run until completion or time out after five minutes, flow executions let you run flows asynchronously for longer durations. Flow executions also yield control so…",
            ),
        ),
        (
            "StopFlowExecution",
            deferred_missing_binding(
                &[
                    "flowIdentifier",
                    "flowAliasIdentifier",
                    "executionIdentifier",
                ],
                "Stops an Amazon Bedrock flow's execution. This operation prevents further processing of the flow and changes the execution status to Aborted .",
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
            "UpdateSession",
            deferred_missing_binding(
                &["sessionIdentifier"],
                "Updates the metadata or encryption settings of a session. For more information about sessions, see Store and retrieve conversation history and context with Amazon Bedrock sessions .",
            ),
        ),
    ])
}
