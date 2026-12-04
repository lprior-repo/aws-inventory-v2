use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_batch_put_asset_property_value;
mod op_create_access_policy;
mod op_create_application;
mod op_create_asset;
mod op_create_asset_model;
mod op_create_computation_model;
mod op_create_dashboard;
mod op_create_dataset;
mod op_create_gateway;
mod op_create_pipeline;
mod op_create_portal;
mod op_create_project;
mod op_create_task;
mod op_create_workspace;
mod op_describe_time_series;

fn client(context: &Context) -> Result<aws_sdk_iotsitewise::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_iotsitewise::Client>("aws_sdk_iotsitewise", context.max_body_bytes(), || {
        let config = aws_sdk_iotsitewise::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_iotsitewise::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "BatchPutAssetPropertyValue" | "batch_put_asset_property_value" | "CreateAccessPolicy" | "create_access_policy" | "CreateApplication" | "create_application" | "CreateAsset" | "create_asset" | "CreateAssetModel" | "create_asset_model" | "CreateComputationModel" | "create_computation_model" | "CreateDashboard" | "create_dashboard" | "CreateDataset" | "create_dataset" | "CreateGateway" | "create_gateway" | "CreatePipeline" | "create_pipeline" | "CreatePortal" | "create_portal" | "CreateProject" | "create_project" | "CreateTask" | "create_task" | "CreateWorkspace" | "create_workspace" | "DescribeTimeSeries" | "describe_time_series")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "BatchPutAssetPropertyValue" | "batch_put_asset_property_value" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_batch_put_asset_property_value::invoke(context, input)); future.await }
        "CreateAccessPolicy" | "create_access_policy" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_access_policy::invoke(context, input)); future.await }
        "CreateApplication" | "create_application" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_application::invoke(context, input)); future.await }
        "CreateAsset" | "create_asset" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_asset::invoke(context, input)); future.await }
        "CreateAssetModel" | "create_asset_model" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_asset_model::invoke(context, input)); future.await }
        "CreateComputationModel" | "create_computation_model" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_computation_model::invoke(context, input)); future.await }
        "CreateDashboard" | "create_dashboard" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_dashboard::invoke(context, input)); future.await }
        "CreateDataset" | "create_dataset" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_dataset::invoke(context, input)); future.await }
        "CreateGateway" | "create_gateway" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_gateway::invoke(context, input)); future.await }
        "CreatePipeline" | "create_pipeline" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_pipeline::invoke(context, input)); future.await }
        "CreatePortal" | "create_portal" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_portal::invoke(context, input)); future.await }
        "CreateProject" | "create_project" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_project::invoke(context, input)); future.await }
        "CreateTask" | "create_task" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_task::invoke(context, input)); future.await }
        "CreateWorkspace" | "create_workspace" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_workspace::invoke(context, input)); future.await }
        "DescribeTimeSeries" | "describe_time_series" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_time_series::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "iotsitewise"))),
    }
}
