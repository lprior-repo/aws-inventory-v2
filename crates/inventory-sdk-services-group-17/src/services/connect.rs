use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "DescribeInstance" | "describe_instance" | "ListAgentStatuses" | "list_agent_statuses" | "ListContactFlowModules" | "list_contact_flow_modules" | "ListContactFlows" | "list_contact_flows" | "ListHoursOfOperations" | "list_hours_of_operations" | "ListInstances" | "list_instances" | "ListPhoneNumbersV2" | "list_phone_numbers_v2" | "ListPrompts" | "list_prompts" | "ListQueues" | "list_queues" | "ListQuickConnects" | "list_quick_connects" | "ListRoutingProfiles" | "list_routing_profiles" | "ListSecurityProfiles" | "list_security_profiles" | "ListTrafficDistributionGroups" | "list_traffic_distribution_groups" | "ListUserHierarchyGroups" | "list_user_hierarchy_groups" | "ListUsers" | "list_users" | "ListViews" | "list_views")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeInstance" | "describe_instance" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_instance::invoke(context, input)); future.await }
        "ListAgentStatuses" | "list_agent_statuses" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_agent_statuses::invoke(context, input)); future.await }
        "ListContactFlowModules" | "list_contact_flow_modules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_contact_flow_modules::invoke(context, input)); future.await }
        "ListContactFlows" | "list_contact_flows" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_contact_flows::invoke(context, input)); future.await }
        "ListHoursOfOperations" | "list_hours_of_operations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_hours_of_operations::invoke(context, input)); future.await }
        "ListInstances" | "list_instances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_instances::invoke(context, input)); future.await }
        "ListPhoneNumbersV2" | "list_phone_numbers_v2" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_phone_numbers_v2::invoke(context, input)); future.await }
        "ListPrompts" | "list_prompts" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_prompts::invoke(context, input)); future.await }
        "ListQueues" | "list_queues" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_queues::invoke(context, input)); future.await }
        "ListQuickConnects" | "list_quick_connects" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_quick_connects::invoke(context, input)); future.await }
        "ListRoutingProfiles" | "list_routing_profiles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_routing_profiles::invoke(context, input)); future.await }
        "ListSecurityProfiles" | "list_security_profiles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_security_profiles::invoke(context, input)); future.await }
        "ListTrafficDistributionGroups" | "list_traffic_distribution_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_traffic_distribution_groups::invoke(context, input)); future.await }
        "ListUserHierarchyGroups" | "list_user_hierarchy_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_user_hierarchy_groups::invoke(context, input)); future.await }
        "ListUsers" | "list_users" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_users::invoke(context, input)); future.await }
        "ListViews" | "list_views" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_views::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "connect"))),
    }
}
