use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "gamelift/op_describe_alias.rs"]
mod op_describe_alias;
#[path = "gamelift/op_describe_build.rs"]
mod op_describe_build;
#[path = "gamelift/op_describe_fleet_attributes.rs"]
mod op_describe_fleet_attributes;
#[path = "gamelift/op_describe_game_server_instances.rs"]
mod op_describe_game_server_instances;
#[path = "gamelift/op_describe_instances.rs"]
mod op_describe_instances;
#[path = "gamelift/op_describe_matchmaking_rule_sets.rs"]
mod op_describe_matchmaking_rule_sets;
#[path = "gamelift/op_describe_scaling_policies.rs"]
mod op_describe_scaling_policies;
#[path = "gamelift/op_list_aliases.rs"]
mod op_list_aliases;
#[path = "gamelift/op_list_builds.rs"]
mod op_list_builds;
#[path = "gamelift/op_list_compute.rs"]
mod op_list_compute;
#[path = "gamelift/op_list_container_fleets.rs"]
mod op_list_container_fleets;
#[path = "gamelift/op_list_game_server_groups.rs"]
mod op_list_game_server_groups;
#[path = "gamelift/op_list_game_servers.rs"]
mod op_list_game_servers;
#[path = "gamelift/op_list_locations.rs"]
mod op_list_locations;
#[path = "gamelift/op_list_scripts.rs"]
mod op_list_scripts;

fn client(context: &Context) -> Result<aws_sdk_gamelift::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_gamelift::Client>("aws_sdk_gamelift", context.max_body_bytes(), || {
        let config = aws_sdk_gamelift::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_gamelift::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeAlias" | "describe_alias" | "DescribeBuild" | "describe_build" | "DescribeFleetAttributes" | "describe_fleet_attributes" | "DescribeGameServerInstances" | "describe_game_server_instances" | "DescribeInstances" | "describe_instances" | "DescribeMatchmakingRuleSets" | "describe_matchmaking_rule_sets" | "DescribeScalingPolicies" | "describe_scaling_policies" | "ListAliases" | "list_aliases" | "ListBuilds" | "list_builds" | "ListCompute" | "list_compute" | "ListContainerFleets" | "list_container_fleets" | "ListGameServerGroups" | "list_game_server_groups" | "ListGameServers" | "list_game_servers" | "ListLocations" | "list_locations" | "ListScripts" | "list_scripts")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeAlias" | "describe_alias" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_alias::invoke(context, input)); future.await }
        "DescribeBuild" | "describe_build" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_build::invoke(context, input)); future.await }
        "DescribeFleetAttributes" | "describe_fleet_attributes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_fleet_attributes::invoke(context, input)); future.await }
        "DescribeGameServerInstances" | "describe_game_server_instances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_game_server_instances::invoke(context, input)); future.await }
        "DescribeInstances" | "describe_instances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_instances::invoke(context, input)); future.await }
        "DescribeMatchmakingRuleSets" | "describe_matchmaking_rule_sets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_matchmaking_rule_sets::invoke(context, input)); future.await }
        "DescribeScalingPolicies" | "describe_scaling_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_scaling_policies::invoke(context, input)); future.await }
        "ListAliases" | "list_aliases" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_aliases::invoke(context, input)); future.await }
        "ListBuilds" | "list_builds" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_builds::invoke(context, input)); future.await }
        "ListCompute" | "list_compute" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_compute::invoke(context, input)); future.await }
        "ListContainerFleets" | "list_container_fleets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_container_fleets::invoke(context, input)); future.await }
        "ListGameServerGroups" | "list_game_server_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_game_server_groups::invoke(context, input)); future.await }
        "ListGameServers" | "list_game_servers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_game_servers::invoke(context, input)); future.await }
        "ListLocations" | "list_locations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_locations::invoke(context, input)); future.await }
        "ListScripts" | "list_scripts" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_scripts::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "gamelift"))),
    }
}
