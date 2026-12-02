use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "bedrock-agentcore-control" => {
        "ListApiKeyCredentialProviders" => "AWS::BedrockAgentCore::ApiKeyCredentialProvider",
        "ListHarnesses" => "AWS::BedrockAgentCore::Harness",
        "ListMemories" => "AWS::BedrockAgentCore::Memory",
        "ListOauth2CredentialProviders" => "AWS::BedrockAgentCore::OAuth2CredentialProvider",
        "ListOnlineEvaluationConfigs" => "AWS::BedrockAgentCore::OnlineEvaluationConfig",
        "ListPaymentCredentialProviders" => "AWS::BedrockAgentCore::PaymentCredentialProvider",
        "ListPaymentManagers" => "AWS::BedrockAgentCore::PaymentManager",
        "ListPolicyEngineSummaries" => "AWS::BedrockAgentCore::PolicyEngine",
        "ListRegistries" => "AWS::ApiOnly::BedrockAgentCoreRegistry",
        "ListWorkloadIdentities" => "AWS::BedrockAgentCore::WorkloadIdentity",
    },
    "bedrock-data-automation" => {
        "ListBlueprints" => "AWS::Bedrock::Blueprint",
        "ListDataAutomationLibraries" => "AWS::Bedrock::DataAutomationLibrary",
        "ListDataAutomationProjects" => "AWS::Bedrock::DataAutomationProject",
    },
    "bedrock-runtime" => {
        "ListAsyncInvokes" => "AWS::ApiOnly::BedrockAsyncInvocation",
    },
    "bedrock" => {
        "GetCustomModel" => "AWS::ApiOnly::BedrockCustomModel",
        "GetImportedModel" => "AWS::ApiOnly::BedrockImportedModel",
        "GetProvisionedModelThroughput" => "AWS::ApiOnly::BedrockProvisionedModelThroughput",
        "ListAdvancedPromptOptimizationJobs" => "AWS::ApiOnly::BedrockAdvancedPromptOptimizationJob",
        "ListAutomatedReasoningPolicies" => "AWS::Bedrock::AutomatedReasoningPolicy",
        "ListCustomModelDeployments" => "AWS::ApiOnly::BedrockCustomModelDeployment",
        "ListCustomModels" => "AWS::ApiOnly::BedrockCustomModel",
        "ListEvaluationJobs" => "AWS::ApiOnly::BedrockEvaluationJob",
        "ListGuardrails" => "AWS::Bedrock::Guardrail",
        "ListImportedModels" => "AWS::ApiOnly::BedrockImportedModel",
        "ListMarketplaceModelEndpoints" => "AWS::ApiOnly::BedrockMarketplaceModelEndpoint",
    },
];
