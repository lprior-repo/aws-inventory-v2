use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "bcm-pricing-calculator" => {
        "ListBillScenarios" => "AWS::ApiOnly::BCMPricingCalculatorBillScenario",
        "ListWorkloadEstimates" => "AWS::ApiOnly::BCMPricingCalculatorWorkloadEstimate",
    },
    "bedrock" => {
        "ListPromptRouters" => "AWS::Bedrock::IntelligentPromptRouter",
    },
    "bedrock-agent" => {
        "GetKnowledgeBase" => "AWS::Bedrock::KnowledgeBase",
        "ListAgents" => "AWS::Bedrock::Agent",
        "ListFlows" => "AWS::Bedrock::Flow",
        "ListKnowledgeBases" => "AWS::Bedrock::KnowledgeBase",
        "ListPrompts" => "AWS::Bedrock::Prompt",
        "ListRetrievalInstructions" => "AWS::ApiOnly::BedrockRetrievalInstruction",
    },
    "bedrock-agentcore-control" => {
        "GetBrowser" => "AWS::BedrockAgentCore::BrowserCustom",
        "GetCodeInterpreter" => "AWS::BedrockAgentCore::CodeInterpreterCustom",
        "ListAgentRuntimes" => "AWS::BedrockAgentCore::Runtime",
        "ListBrowserProfiles" => "AWS::BedrockAgentCore::BrowserProfile",
        "ListBrowsers" => "AWS::BedrockAgentCore::BrowserCustom",
        "ListCapacityProviders" => "AWS::BedrockAgentCore::CapacityProvider",
        "ListCodeInterpreters" => "AWS::BedrockAgentCore::CodeInterpreterCustom",
        "ListConfigurationBundles" => "AWS::BedrockAgentCore::ConfigurationBundle",
        "ListConsentPortals" => "AWS::BedrockAgentCore::ConsentPortal",
        "ListDatasets" => "AWS::BedrockAgentCore::Dataset",
        "ListEvaluators" => "AWS::BedrockAgentCore::Evaluator",
        "ListGateways" => "AWS::BedrockAgentCore::Gateway",
    },
];
