use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "iotsitewise/op_batch_put_asset_property_value.rs"]
mod op_batch_put_asset_property_value;
#[path = "iotsitewise/op_create_access_policy.rs"]
mod op_create_access_policy;
#[path = "iotsitewise/op_create_application.rs"]
mod op_create_application;
#[path = "iotsitewise/op_create_asset.rs"]
mod op_create_asset;
#[path = "iotsitewise/op_create_asset_model.rs"]
mod op_create_asset_model;
#[path = "iotsitewise/op_create_computation_model.rs"]
mod op_create_computation_model;
#[path = "iotsitewise/op_create_dashboard.rs"]
mod op_create_dashboard;
#[path = "iotsitewise/op_create_dataset.rs"]
mod op_create_dataset;
#[path = "iotsitewise/op_create_gateway.rs"]
mod op_create_gateway;
#[path = "iotsitewise/op_create_pipeline.rs"]
mod op_create_pipeline;
#[path = "iotsitewise/op_create_portal.rs"]
mod op_create_portal;
#[path = "iotsitewise/op_create_project.rs"]
mod op_create_project;
#[path = "iotsitewise/op_create_task.rs"]
mod op_create_task;
#[path = "iotsitewise/op_create_workspace.rs"]
mod op_create_workspace;
#[path = "iotsitewise/op_describe_time_series.rs"]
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
