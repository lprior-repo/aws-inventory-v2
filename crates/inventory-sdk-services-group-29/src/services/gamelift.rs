use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "DescribeAlias" | "describe_alias" => true,
        "DescribeBuild" | "describe_build" => true,
        "DescribeFleetAttributes" | "describe_fleet_attributes" => true,
        "DescribeGameServerInstances" | "describe_game_server_instances" => true,
        "DescribeInstances" | "describe_instances" => true,
        "DescribeMatchmakingRuleSets" | "describe_matchmaking_rule_sets" => true,
        "DescribeScalingPolicies" | "describe_scaling_policies" => true,
        "ListAliases" | "list_aliases" => true,
        "ListBuilds" | "list_builds" => true,
        "ListCompute" | "list_compute" => true,
        "ListContainerFleets" | "list_container_fleets" => true,
        "ListGameServerGroups" | "list_game_server_groups" => true,
        "ListGameServers" | "list_game_servers" => true,
        "ListLocations" | "list_locations" => true,
        "ListScripts" | "list_scripts" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeAlias" | "describe_alias" => op_describe_alias::invoke(context, input).await,
        "DescribeBuild" | "describe_build" => op_describe_build::invoke(context, input).await,
        "DescribeFleetAttributes" | "describe_fleet_attributes" => op_describe_fleet_attributes::invoke(context, input).await,
        "DescribeGameServerInstances" | "describe_game_server_instances" => op_describe_game_server_instances::invoke(context, input).await,
        "DescribeInstances" | "describe_instances" => op_describe_instances::invoke(context, input).await,
        "DescribeMatchmakingRuleSets" | "describe_matchmaking_rule_sets" => op_describe_matchmaking_rule_sets::invoke(context, input).await,
        "DescribeScalingPolicies" | "describe_scaling_policies" => op_describe_scaling_policies::invoke(context, input).await,
        "ListAliases" | "list_aliases" => op_list_aliases::invoke(context, input).await,
        "ListBuilds" | "list_builds" => op_list_builds::invoke(context, input).await,
        "ListCompute" | "list_compute" => op_list_compute::invoke(context, input).await,
        "ListContainerFleets" | "list_container_fleets" => op_list_container_fleets::invoke(context, input).await,
        "ListGameServerGroups" | "list_game_server_groups" => op_list_game_server_groups::invoke(context, input).await,
        "ListGameServers" | "list_game_servers" => op_list_game_servers::invoke(context, input).await,
        "ListLocations" | "list_locations" => op_list_locations::invoke(context, input).await,
        "ListScripts" | "list_scripts" => op_list_scripts::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "gamelift"))),
    }
}
