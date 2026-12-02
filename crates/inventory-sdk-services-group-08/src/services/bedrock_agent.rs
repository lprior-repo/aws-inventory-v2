use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "GetKnowledgeBase" | "get_knowledge_base" | "ListAgentActionGroups" | "list_agent_action_groups" | "ListAgentAliases" | "list_agent_aliases" | "ListAgentCollaborators" | "list_agent_collaborators" | "ListAgentKnowledgeBases" | "list_agent_knowledge_bases" | "ListAgents" | "list_agents" | "ListDataSources" | "list_data_sources" | "ListFlowAliases" | "list_flow_aliases" | "ListFlows" | "list_flows" | "ListKnowledgeBases" | "list_knowledge_bases" | "ListPrompts" | "list_prompts" | "ListRetrievalInstructions" | "list_retrieval_instructions" | "ListVpcConfigurations" | "list_vpc_configurations")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetKnowledgeBase" | "get_knowledge_base" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_knowledge_base::invoke(context, input)); future.await }
        "ListAgentActionGroups" | "list_agent_action_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_agent_action_groups::invoke(context, input)); future.await }
        "ListAgentAliases" | "list_agent_aliases" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_agent_aliases::invoke(context, input)); future.await }
        "ListAgentCollaborators" | "list_agent_collaborators" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_agent_collaborators::invoke(context, input)); future.await }
        "ListAgentKnowledgeBases" | "list_agent_knowledge_bases" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_agent_knowledge_bases::invoke(context, input)); future.await }
        "ListAgents" | "list_agents" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_agents::invoke(context, input)); future.await }
        "ListDataSources" | "list_data_sources" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_data_sources::invoke(context, input)); future.await }
        "ListFlowAliases" | "list_flow_aliases" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_flow_aliases::invoke(context, input)); future.await }
        "ListFlows" | "list_flows" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_flows::invoke(context, input)); future.await }
        "ListKnowledgeBases" | "list_knowledge_bases" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_knowledge_bases::invoke(context, input)); future.await }
        "ListPrompts" | "list_prompts" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_prompts::invoke(context, input)); future.await }
        "ListRetrievalInstructions" | "list_retrieval_instructions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_retrieval_instructions::invoke(context, input)); future.await }
        "ListVpcConfigurations" | "list_vpc_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_vpc_configurations::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "bedrock-agent"))),
    }
}
