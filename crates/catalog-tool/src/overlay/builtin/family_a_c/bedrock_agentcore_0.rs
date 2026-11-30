use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "BatchCreateMemoryRecords",
            deferred_missing_binding(
                &["memoryId", "records"],
                "Creates multiple memory records in a single batch operation for the specified memory with custom content.",
            ),
        ),
        (
            "BatchDeleteMemoryRecords",
            deferred_missing_binding(
                &["memoryId", "records"],
                "Deletes multiple memory records in a single batch operation from the specified memory.",
            ),
        ),
        (
            "BatchUpdateMemoryRecords",
            deferred_missing_binding(
                &["memoryId", "records"],
                "Updates multiple memory records with custom content in a single batch operation within the specified memory.",
            ),
        ),
        (
            "CompleteResourceTokenAuth",
            deferred_missing_binding(
                &["userIdentifier", "sessionUri"],
                "Confirms the user authentication session for obtaining OAuth2.0 tokens for a resource.",
            ),
        ),
        (
            "CreateABTest",
            deferred_missing_binding(
                &[
                    "name",
                    "gatewayArn",
                    "variants",
                    "evaluationConfig",
                    "roleArn",
                ],
                "Creates an A/B test for comparing agent configurations. A/B tests split traffic between a control variant and a treatment variant through a gateway, then evaluate performance using online evaluation configurations to determine…",
            ),
        ),
        (
            "CreateEvent",
            deferred_missing_binding(
                &["memoryId", "actorId", "eventTimestamp", "payload"],
                "Creates an event in an AgentCore Memory resource. Events represent interactions or activities that occur within a session and are associated with specific actors. To use this operation, you must have the…",
            ),
        ),
        (
            "CreatePaymentInstrument",
            deferred_missing_binding(
                &[
                    "paymentManagerArn",
                    "paymentConnectorId",
                    "paymentInstrumentType",
                    "paymentInstrumentDetails",
                ],
                "Create a new payment instrument for a connector.",
            ),
        ),
        (
            "CreatePaymentSession",
            deferred_missing_binding(
                &["paymentManagerArn", "expiryTimeInMinutes"],
                "Create a new payment session.",
            ),
        ),
        (
            "DeleteABTest",
            deferred_missing_binding(
                &["abTestId"],
                "Deletes an A/B test and its associated gateway rules.",
            ),
        ),
        (
            "DeleteBatchEvaluation",
            deferred_missing_binding(
                &["batchEvaluationId"],
                "Deletes a batch evaluation and its associated results.",
            ),
        ),
        (
            "DeleteCapacityProviderSession",
            deferred_missing_binding(
                &["capacityProviderId", "sessionId"],
                "Deletes a session associated with a capacity provider in Amazon Bedrock AgentCore and makes the session unavailable for further use. To delete a capacity provider session, specify both the capacity provider identifier and the…",
            ),
        ),
        (
            "DeleteEvent",
            deferred_missing_binding(
                &["memoryId", "sessionId", "eventId", "actorId"],
                "Deletes an event from an AgentCore Memory resource. When you delete an event, it is permanently removed. To use this operation, you must have the bedrock-agentcore:DeleteEvent permission.",
            ),
        ),
        (
            "DeleteMemoryRecord",
            deferred_missing_binding(
                &["memoryId", "memoryRecordId"],
                "Deletes a memory record from an AgentCore Memory resource. When you delete a memory record, it is permanently removed. To use this operation, you must have the bedrock-agentcore:DeleteMemoryRecord permission.",
            ),
        ),
        (
            "DeletePaymentInstrument",
            deferred_missing_binding(
                &[
                    "paymentManagerArn",
                    "paymentConnectorId",
                    "paymentInstrumentId",
                ],
                "Deletes a payment instrument. This is a soft delete operation that preserves the record for audit and compliance purposes.",
            ),
        ),
        (
            "DeletePaymentSession",
            deferred_missing_binding(
                &["paymentManagerArn", "paymentSessionId"],
                "Deletes a payment session. This permanently removes the payment session record.",
            ),
        ),
        (
            "DeleteRecommendation",
            deferred_missing_binding(
                &["recommendationId"],
                "Deletes a recommendation and its associated results.",
            ),
        ),
        (
            "Evaluate",
            deferred_missing_binding(
                &["evaluatorId", "evaluationInput"],
                "Performs on-demand evaluation of agent traces using a specified evaluator. This synchronous API accepts traces in OpenTelemetry format and returns immediate scoring results with detailed explanations.",
            ),
        ),
        (
            "GetABTest",
            deferred_missing_binding(
                &["abTestId"],
                "Retrieves detailed information about an A/B test, including its configuration, status, and statistical results.",
            ),
        ),
        (
            "GetAgentCard",
            deferred_missing_binding(
                &["agentRuntimeArn"],
                "Retrieves the A2A agent card associated with an AgentCore Runtime agent.",
            ),
        ),
        (
            "GetAgentInsight",
            deferred(
                "Runtime AgentInsight detail operation on bedrock-agentcore data-plane service. Returns the full Agent Insight including sample sessions and root causes; not an inventory resource.",
            ),
        ),
        (
            "GetDatasetGeneration",
            deferred(
                "Runtime DatasetGeneration detail operation on bedrock-agentcore data-plane service. Returns generation progress counts and request details for a dataset generation; not an inventory resource.",
            ),
        ),
        (
            "GetBatchEvaluation",
            deferred_missing_binding(
                &["batchEvaluationId"],
                "Retrieves detailed information about a batch evaluation, including its status, configuration, results, and any error details.",
            ),
        ),
        (
            "GetBrowserSession",
            deferred_missing_binding(
                &["browserIdentifier", "sessionId"],
                "Retrieves detailed information about a specific browser session in Amazon Bedrock AgentCore. This operation returns the session's configuration, current status, associated streams, and metadata. To get a browser session, you must…",
            ),
        ),
        (
            "GetCodeInterpreterSession",
            deferred_missing_binding(
                &["codeInterpreterIdentifier", "sessionId"],
                "Retrieves detailed information about a specific code interpreter session in Amazon Bedrock AgentCore. This operation returns the session's configuration, current status, and metadata. To get a code interpreter session, you must…",
            ),
        ),
        (
            "GetEvent",
            deferred_missing_binding(
                &["memoryId", "sessionId", "actorId", "eventId"],
                "Retrieves information about a specific event in an AgentCore Memory resource. To use this operation, you must have the bedrock-agentcore:GetEvent permission.",
            ),
        ),
        (
            "GetMemoryRecord",
            deferred_missing_binding(
                &["memoryId", "memoryRecordId"],
                "Retrieves a specific memory record from an AgentCore Memory resource. To use this operation, you must have the bedrock-agentcore:GetMemoryRecord permission.",
            ),
        ),
        (
            "GetPaymentInstrument",
            deferred_missing_binding(
                &["paymentManagerArn", "paymentInstrumentId"],
                "Get a payment instrument by ID.",
            ),
        ),
        (
            "GetPaymentInstrumentBalance",
            deferred_missing_binding(
                &[
                    "paymentManagerArn",
                    "paymentConnectorId",
                    "paymentInstrumentId",
                    "chain",
                    "token",
                ],
                "Get the balance of a payment instrument.",
            ),
        ),
        (
            "GetPaymentSession",
            deferred_missing_binding(
                &["paymentManagerArn", "paymentSessionId"],
                "Get a payment session.",
            ),
        ),
        (
            "GetRecommendation",
            deferred_missing_binding(
                &["recommendationId"],
                "Retrieves detailed information about a recommendation, including its configuration, status, and results.",
            ),
        ),
        (
            "GetResourceApiKey",
            deferred_missing_binding(
                &["workloadIdentityToken", "resourceCredentialProviderName"],
                "Retrieves the API key associated with an API key credential provider.",
            ),
        ),
        (
            "GetResourceOauth2Token",
            deferred_missing_binding(
                &[
                    "workloadIdentityToken",
                    "resourceCredentialProviderName",
                    "scopes",
                    "oauth2Flow",
                ],
                "Returns the OAuth 2.0 token of the provided resource.",
            ),
        ),
        (
            "GetResourcePaymentToken",
            deferred_missing_binding(
                &[
                    "workloadIdentityToken",
                    "resourceCredentialProviderName",
                    "paymentTokenRequest",
                ],
                "Generates authentication tokens for payment providers that use vendor-specific authentication mechanisms.",
            ),
        ),
        (
            "GetWorkloadAccessToken",
            deferred_missing_binding(
                &["workloadName"],
                "Obtains a workload access token for agentic workloads not acting on behalf of a user.",
            ),
        ),
        (
            "GetWorkloadAccessTokenForJWT",
            deferred_missing_binding(
                &["workloadName", "userToken"],
                "Obtains a workload access token for agentic workloads acting on behalf of a user, using a JWT token.",
            ),
        ),
        (
            "GetWorkloadAccessTokenForUserId",
            deferred_missing_binding(
                &["workloadName", "userId"],
                "Obtains a workload access token for agentic workloads acting on behalf of a user, using the user's ID.",
            ),
        ),
        (
            "IngestData",
            deferred_missing_binding(
                &["memoryId", "source", "contentTimestamp", "actorId"],
                "Submits content directly for ingestion to generate long-term memory records in a AgentCore Memory resource. To use this operation, you must have the bedrock-agentcore:IngestData permission.",
            ),
        ),
        (
            "InvokeAgentRuntime",
            deferred_missing_binding(
                &["agentRuntimeArn", "payload"],
                "Sends a request to an agent or tool hosted in an Amazon Bedrock AgentCore Runtime and receives responses in real-time. To invoke an agent, you can specify either the AgentCore Runtime ARN or the agent ID with an account ID, and…",
            ),
        ),
        (
            "InvokeAgentRuntimeCommand",
            deferred_missing_binding(
                &["agentRuntimeArn", "body"],
                "Executes a command in a runtime session container and streams the output back to the caller. This operation allows you to run shell commands within the agent runtime environment and receive real-time streaming responses including…",
            ),
        ),
        (
            "InvokeBrowser",
            deferred_missing_binding(
                &["browserIdentifier", "sessionId", "action"],
                "Invokes an operating system-level action on a browser session in Amazon Bedrock AgentCore. This operation provides direct OS-level control over browser sessions, enabling mouse actions, keyboard input, and screenshots that the…",
            ),
        ),
        (
            "InvokeCodeInterpreter",
            deferred_missing_binding(
                &["codeInterpreterIdentifier", "name"],
                "Executes code within an active code interpreter session in Amazon Bedrock AgentCore. This operation processes the provided code, runs it in a secure environment, and returns the execution results including output, errors, and…",
            ),
        ),
        (
            "InvokeHarness",
            deferred_missing_binding(
                &["harnessArn", "runtimeSessionId", "messages"],
                "Operation to invoke a Harness.",
            ),
        ),
        (
            "InvokeWebSearch",
            deferred_missing_binding(
                &["webSearchId", "searchQuery"],
                "Searches the web and returns a ranked list of results. Each result includes a text extract from the page. You can filter the results by domain and by publication date. To use this operation, you must have the…",
            ),
        ),
        (
            "ListABTests",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is abTests; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists all A/B tests in the account.",
            ),
        ),
        (
            "ListAgentInsights",
            deferred(
                "Runtime AgentInsight list operation on bedrock-agentcore data-plane service. Lists detected Agent Insights across sessions; not an inventory resource.",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListActors",
            deferred_missing_binding(
                &["memoryId"],
                "Lists all actors in an AgentCore Memory resource. We recommend using pagination to ensure that the operation returns quickly and successfully. To use this operation, you must have the bedrock-agentcore:ListActors permission.",
            ),
        ),
        (
            "ListBatchEvaluations",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is batchEvaluations; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists all batch evaluations in the account, providing summary information about each evaluation's status and configuration.",
            ),
        ),
        (
            "ListDatasetGenerations",
            deferred(
                "Runtime DatasetGeneration list operation on bedrock-agentcore data-plane service. Lists dataset generations for a dataset; not an inventory resource.",
            ),
        ),
        (
            "ListBrowserSessions",
            deferred_missing_binding(
                &["browserIdentifier"],
                "Retrieves a list of browser sessions in Amazon Bedrock AgentCore that match the specified criteria. This operation returns summary information about each session, including identifiers, status, and timestamps. You can filter the…",
            ),
        ),
        (
            "ListCodeInterpreterSessions",
            deferred_missing_binding(
                &["codeInterpreterIdentifier"],
                "Retrieves a list of code interpreter sessions in Amazon Bedrock AgentCore that match the specified criteria. This operation returns summary information about each session, including identifiers, status, and timestamps. You can…",
            ),
        ),
        ("ListEvents", denied(DenyReason::Content)),
        (
            "ListMemoryExtractionJobs",
            deferred_missing_binding(
                &["memoryId"],
                "Lists all long-term memory extraction jobs that are eligible to be started with optional filtering. To use this operation, you must have the bedrock-agentcore:ListMemoryExtractionJobs permission.",
            ),
        ),
        ("ListMemoryRecords", denied(DenyReason::Content)),
        (
            "ListPaymentInstruments",
            deferred_missing_binding(
                &["paymentManagerArn"],
                "List payment instruments for a manager.",
            ),
        ),
        (
            "ListPaymentSessions",
            deferred_missing_binding(&["paymentManagerArn"], "List payment sessions."),
        ),
        (
            "ListRecommendations",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is recommendationSummaries; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists all recommendations in the account, with optional filtering by status.",
            ),
        ),
        (
            "ListSessions",
            deferred_missing_binding(
                &["memoryId", "actorId"],
                "Lists sessions in an AgentCore Memory resource based on specified criteria. We recommend using pagination to ensure that the operation returns quickly and successfully. Empty sessions are automatically deleted after one day. To…",
            ),
        ),
        (
            "ProcessPayment",
            deferred_missing_binding(
                &[
                    "paymentManagerArn",
                    "paymentSessionId",
                    "paymentInstrumentId",
                    "paymentType",
                    "paymentInput",
                ],
                "Processes a payment using a payment instrument within a payment session.",
            ),
        ),
        (
            "RetrieveMemoryRecords",
            deferred_missing_binding(
                &["memoryId", "searchCriteria"],
                "Searches for and retrieves memory records from an AgentCore Memory resource based on specified search criteria. We recommend using pagination to ensure that the operation returns quickly and successfully. To use this operation,…",
            ),
        ),
        (
            "SaveBrowserSessionProfile",
            deferred_missing_binding(
                &["profileIdentifier", "browserIdentifier", "sessionId"],
                "Saves the current state of a browser session as a reusable profile in Amazon Bedrock AgentCore. A browser profile captures persistent browser data such as cookies and local storage from an active session, enabling you to reuse…",
            ),
        ),
        (
            "SearchRegistryRecords",
            deferred_missing_binding(
                &["searchQuery", "registryIds"],
                "Searches for registry records using semantic, lexical, or hybrid queries. Returns metadata for matching records ordered by relevance within the specified registry.",
            ),
        ),
        (
            "StartBatchEvaluation",
            deferred_missing_binding(
                &["batchEvaluationName", "dataSourceConfig"],
                "Starts a batch evaluation job that evaluates agent performance across multiple sessions. Batch evaluations pull agent traces from CloudWatch Logs or an existing online evaluation configuration and run specified evaluators and…",
            ),
        ),
        (
            "StartBrowserSession",
            deferred_missing_binding(
                &["browserIdentifier"],
                "Creates and initializes a browser session in Amazon Bedrock AgentCore. The session enables agents to navigate and interact with web content, extract information from websites, and perform web-based tasks as part of their response…",
            ),
        ),
        (
            "StartCodeInterpreterSession",
            deferred_missing_binding(
                &["codeInterpreterIdentifier"],
                "Creates and initializes a code interpreter session in Amazon Bedrock AgentCore. The session enables agents to execute code as part of their response generation, supporting programming languages such as Python for data analysis,…",
            ),
        ),
        (
            "StartMemoryExtractionJob",
            deferred_missing_binding(
                &["memoryId", "extractionJob"],
                "Starts a memory extraction job that processes events that failed extraction previously in an AgentCore Memory resource and produces structured memory records. When earlier extraction attempts have left events unprocessed, this…",
            ),
        ),
        (
            "StartRecommendation",
            deferred_missing_binding(
                &["name", "type", "recommendationConfig"],
                "Starts a recommendation job that analyzes agent traces and generates optimization suggestions for system prompts or tool descriptions to improve agent performance.",
            ),
        ),
        (
            "StopBatchEvaluation",
            deferred_missing_binding(
                &["batchEvaluationId"],
                "Stops a running batch evaluation. Sessions that have already been evaluated retain their results.",
            ),
        ),
        (
            "StopBrowserSession",
            deferred_missing_binding(
                &["browserIdentifier", "sessionId"],
                "Terminates an active browser session in Amazon Bedrock AgentCore. This operation stops the session, releases associated resources, and makes the session unavailable for further use. To stop a browser session, you must specify…",
            ),
        ),
        (
            "StopCodeInterpreterSession",
            deferred_missing_binding(
                &["codeInterpreterIdentifier", "sessionId"],
                "Terminates an active code interpreter session in Amazon Bedrock AgentCore. This operation stops the session, releases associated resources, and makes the session unavailable for further use. To stop a code interpreter session,…",
            ),
        ),
        (
            "StopRuntimeSession",
            deferred_missing_binding(
                &["runtimeSessionId", "agentRuntimeArn"],
                "Stops a session that is running in an running AgentCore Runtime agent.",
            ),
        ),
        (
            "UpdateABTest",
            deferred_missing_binding(
                &["abTestId"],
                "Updates an A/B test's configuration, including variants, traffic allocation, evaluation settings, or execution status.",
            ),
        ),
        (
            "UpdateBrowserStream",
            deferred_missing_binding(
                &["browserIdentifier", "sessionId", "streamUpdate"],
                "Updates a browser stream. To use this operation, you must have permissions to perform the bedrock:UpdateBrowserStream action.",
            ),
        ),
    ])
}
