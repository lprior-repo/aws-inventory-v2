use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "bedrock_agent/op_get_knowledge_base.rs"]
mod op_get_knowledge_base;
#[path = "bedrock_agent/op_list_agent_action_groups.rs"]
mod op_list_agent_action_groups;
#[path = "bedrock_agent/op_list_agent_aliases.rs"]
mod op_list_agent_aliases;
#[path = "bedrock_agent/op_list_agent_collaborators.rs"]
mod op_list_agent_collaborators;
#[path = "bedrock_agent/op_list_agent_knowledge_bases.rs"]
mod op_list_agent_knowledge_bases;
#[path = "bedrock_agent/op_list_agents.rs"]
mod op_list_agents;
#[path = "bedrock_agent/op_list_data_sources.rs"]
mod op_list_data_sources;
#[path = "bedrock_agent/op_list_flow_aliases.rs"]
mod op_list_flow_aliases;
#[path = "bedrock_agent/op_list_flows.rs"]
mod op_list_flows;
#[path = "bedrock_agent/op_list_knowledge_bases.rs"]
mod op_list_knowledge_bases;
#[path = "bedrock_agent/op_list_prompts.rs"]
mod op_list_prompts;
#[path = "bedrock_agent/op_list_retrieval_instructions.rs"]
mod op_list_retrieval_instructions;
#[path = "bedrock_agent/op_list_vpc_configurations.rs"]
mod op_list_vpc_configurations;

fn client(context: &Context) -> Result<aws_sdk_bedrockagent::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_bedrockagent::Client>("aws_sdk_bedrockagent", context.max_body_bytes(), || {
        let config = aws_sdk_bedrockagent::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_bedrockagent::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "GetKnowledgeBase" | "get_knowledge_base" => true,
        "ListAgentActionGroups" | "list_agent_action_groups" => true,
        "ListAgentAliases" | "list_agent_aliases" => true,
        "ListAgentCollaborators" | "list_agent_collaborators" => true,
        "ListAgentKnowledgeBases" | "list_agent_knowledge_bases" => true,
        "ListAgents" | "list_agents" => true,
        "ListDataSources" | "list_data_sources" => true,
        "ListFlowAliases" | "list_flow_aliases" => true,
        "ListFlows" | "list_flows" => true,
        "ListKnowledgeBases" | "list_knowledge_bases" => true,
        "ListPrompts" | "list_prompts" => true,
        "ListRetrievalInstructions" | "list_retrieval_instructions" => true,
        "ListVpcConfigurations" | "list_vpc_configurations" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetKnowledgeBase" | "get_knowledge_base" => op_get_knowledge_base::invoke(context, input).await,
        "ListAgentActionGroups" | "list_agent_action_groups" => op_list_agent_action_groups::invoke(context, input).await,
        "ListAgentAliases" | "list_agent_aliases" => op_list_agent_aliases::invoke(context, input).await,
        "ListAgentCollaborators" | "list_agent_collaborators" => op_list_agent_collaborators::invoke(context, input).await,
        "ListAgentKnowledgeBases" | "list_agent_knowledge_bases" => op_list_agent_knowledge_bases::invoke(context, input).await,
        "ListAgents" | "list_agents" => op_list_agents::invoke(context, input).await,
        "ListDataSources" | "list_data_sources" => op_list_data_sources::invoke(context, input).await,
        "ListFlowAliases" | "list_flow_aliases" => op_list_flow_aliases::invoke(context, input).await,
        "ListFlows" | "list_flows" => op_list_flows::invoke(context, input).await,
        "ListKnowledgeBases" | "list_knowledge_bases" => op_list_knowledge_bases::invoke(context, input).await,
        "ListPrompts" | "list_prompts" => op_list_prompts::invoke(context, input).await,
        "ListRetrievalInstructions" | "list_retrieval_instructions" => op_list_retrieval_instructions::invoke(context, input).await,
        "ListVpcConfigurations" | "list_vpc_configurations" => op_list_vpc_configurations::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "bedrock-agent"))),
    }
}
