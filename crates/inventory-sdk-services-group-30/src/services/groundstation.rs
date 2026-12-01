use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "groundstation/op_get_mission_profile.rs"]
mod op_get_mission_profile;
#[path = "groundstation/op_list_configs.rs"]
mod op_list_configs;
#[path = "groundstation/op_list_dataflow_endpoint_groups.rs"]
mod op_list_dataflow_endpoint_groups;
#[path = "groundstation/op_list_mission_profiles.rs"]
mod op_list_mission_profiles;
#[path = "groundstation/op_list_satellites.rs"]
mod op_list_satellites;

fn client(context: &Context) -> Result<aws_sdk_groundstation::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_groundstation::Client>("aws_sdk_groundstation", context.max_body_bytes(), || {
        let config = aws_sdk_groundstation::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_groundstation::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "GetMissionProfile" | "get_mission_profile" => true,
        "ListConfigs" | "list_configs" => true,
        "ListDataflowEndpointGroups" | "list_dataflow_endpoint_groups" => true,
        "ListMissionProfiles" | "list_mission_profiles" => true,
        "ListSatellites" | "list_satellites" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetMissionProfile" | "get_mission_profile" => op_get_mission_profile::invoke(context, input).await,
        "ListConfigs" | "list_configs" => op_list_configs::invoke(context, input).await,
        "ListDataflowEndpointGroups" | "list_dataflow_endpoint_groups" => op_list_dataflow_endpoint_groups::invoke(context, input).await,
        "ListMissionProfiles" | "list_mission_profiles" => op_list_mission_profiles::invoke(context, input).await,
        "ListSatellites" | "list_satellites" => op_list_satellites::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "groundstation"))),
    }
}
