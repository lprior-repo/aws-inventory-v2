use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "groundstation/op_create_config.rs"]
mod op_create_config;
#[path = "groundstation/op_create_dataflow_endpoint_group.rs"]
mod op_create_dataflow_endpoint_group;
#[path = "groundstation/op_create_mission_profile.rs"]
mod op_create_mission_profile;
#[path = "groundstation/op_get_dataflow_endpoint_group.rs"]
mod op_get_dataflow_endpoint_group;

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
    matches!(operation, "CreateConfig" | "create_config" | "CreateDataflowEndpointGroup" | "create_dataflow_endpoint_group" | "CreateMissionProfile" | "create_mission_profile" | "GetDataflowEndpointGroup" | "get_dataflow_endpoint_group")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateConfig" | "create_config" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_config::invoke(context, input)); future.await }
        "CreateDataflowEndpointGroup" | "create_dataflow_endpoint_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_dataflow_endpoint_group::invoke(context, input)); future.await }
        "CreateMissionProfile" | "create_mission_profile" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_mission_profile::invoke(context, input)); future.await }
        "GetDataflowEndpointGroup" | "get_dataflow_endpoint_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_dataflow_endpoint_group::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "groundstation"))),
    }
}
