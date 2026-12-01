use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "connect/op_describe_instance.rs"]
mod op_describe_instance;
#[path = "connect/op_list_agent_statuses.rs"]
mod op_list_agent_statuses;
#[path = "connect/op_list_contact_flow_modules.rs"]
mod op_list_contact_flow_modules;
#[path = "connect/op_list_contact_flows.rs"]
mod op_list_contact_flows;
#[path = "connect/op_list_hours_of_operations.rs"]
mod op_list_hours_of_operations;
#[path = "connect/op_list_instances.rs"]
mod op_list_instances;
#[path = "connect/op_list_phone_numbers_v2.rs"]
mod op_list_phone_numbers_v2;
#[path = "connect/op_list_prompts.rs"]
mod op_list_prompts;
#[path = "connect/op_list_queues.rs"]
mod op_list_queues;
#[path = "connect/op_list_quick_connects.rs"]
mod op_list_quick_connects;
#[path = "connect/op_list_routing_profiles.rs"]
mod op_list_routing_profiles;
#[path = "connect/op_list_security_profiles.rs"]
mod op_list_security_profiles;
#[path = "connect/op_list_traffic_distribution_groups.rs"]
mod op_list_traffic_distribution_groups;
#[path = "connect/op_list_user_hierarchy_groups.rs"]
mod op_list_user_hierarchy_groups;
#[path = "connect/op_list_users.rs"]
mod op_list_users;
#[path = "connect/op_list_views.rs"]
mod op_list_views;

fn client(context: &Context) -> Result<aws_sdk_connect::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_connect::Client>("aws_sdk_connect", context.max_body_bytes(), || {
        let config = aws_sdk_connect::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_connect::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "DescribeInstance" | "describe_instance" => true,
        "ListAgentStatuses" | "list_agent_statuses" => true,
        "ListContactFlowModules" | "list_contact_flow_modules" => true,
        "ListContactFlows" | "list_contact_flows" => true,
        "ListHoursOfOperations" | "list_hours_of_operations" => true,
        "ListInstances" | "list_instances" => true,
        "ListPhoneNumbersV2" | "list_phone_numbers_v2" => true,
        "ListPrompts" | "list_prompts" => true,
        "ListQueues" | "list_queues" => true,
        "ListQuickConnects" | "list_quick_connects" => true,
        "ListRoutingProfiles" | "list_routing_profiles" => true,
        "ListSecurityProfiles" | "list_security_profiles" => true,
        "ListTrafficDistributionGroups" | "list_traffic_distribution_groups" => true,
        "ListUserHierarchyGroups" | "list_user_hierarchy_groups" => true,
        "ListUsers" | "list_users" => true,
        "ListViews" | "list_views" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeInstance" | "describe_instance" => op_describe_instance::invoke(context, input).await,
        "ListAgentStatuses" | "list_agent_statuses" => op_list_agent_statuses::invoke(context, input).await,
        "ListContactFlowModules" | "list_contact_flow_modules" => op_list_contact_flow_modules::invoke(context, input).await,
        "ListContactFlows" | "list_contact_flows" => op_list_contact_flows::invoke(context, input).await,
        "ListHoursOfOperations" | "list_hours_of_operations" => op_list_hours_of_operations::invoke(context, input).await,
        "ListInstances" | "list_instances" => op_list_instances::invoke(context, input).await,
        "ListPhoneNumbersV2" | "list_phone_numbers_v2" => op_list_phone_numbers_v2::invoke(context, input).await,
        "ListPrompts" | "list_prompts" => op_list_prompts::invoke(context, input).await,
        "ListQueues" | "list_queues" => op_list_queues::invoke(context, input).await,
        "ListQuickConnects" | "list_quick_connects" => op_list_quick_connects::invoke(context, input).await,
        "ListRoutingProfiles" | "list_routing_profiles" => op_list_routing_profiles::invoke(context, input).await,
        "ListSecurityProfiles" | "list_security_profiles" => op_list_security_profiles::invoke(context, input).await,
        "ListTrafficDistributionGroups" | "list_traffic_distribution_groups" => op_list_traffic_distribution_groups::invoke(context, input).await,
        "ListUserHierarchyGroups" | "list_user_hierarchy_groups" => op_list_user_hierarchy_groups::invoke(context, input).await,
        "ListUsers" | "list_users" => op_list_users::invoke(context, input).await,
        "ListViews" | "list_views" => op_list_views::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "connect"))),
    }
}
