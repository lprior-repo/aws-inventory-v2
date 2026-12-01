use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "BatchPutAssetPropertyValue" | "batch_put_asset_property_value" => true,
        "CreateAccessPolicy" | "create_access_policy" => true,
        "CreateApplication" | "create_application" => true,
        "CreateAsset" | "create_asset" => true,
        "CreateAssetModel" | "create_asset_model" => true,
        "CreateComputationModel" | "create_computation_model" => true,
        "CreateDashboard" | "create_dashboard" => true,
        "CreateDataset" | "create_dataset" => true,
        "CreateGateway" | "create_gateway" => true,
        "CreatePipeline" | "create_pipeline" => true,
        "CreatePortal" | "create_portal" => true,
        "CreateProject" | "create_project" => true,
        "CreateTask" | "create_task" => true,
        "CreateWorkspace" | "create_workspace" => true,
        "DescribeTimeSeries" | "describe_time_series" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "BatchPutAssetPropertyValue" | "batch_put_asset_property_value" => op_batch_put_asset_property_value::invoke(context, input).await,
        "CreateAccessPolicy" | "create_access_policy" => op_create_access_policy::invoke(context, input).await,
        "CreateApplication" | "create_application" => op_create_application::invoke(context, input).await,
        "CreateAsset" | "create_asset" => op_create_asset::invoke(context, input).await,
        "CreateAssetModel" | "create_asset_model" => op_create_asset_model::invoke(context, input).await,
        "CreateComputationModel" | "create_computation_model" => op_create_computation_model::invoke(context, input).await,
        "CreateDashboard" | "create_dashboard" => op_create_dashboard::invoke(context, input).await,
        "CreateDataset" | "create_dataset" => op_create_dataset::invoke(context, input).await,
        "CreateGateway" | "create_gateway" => op_create_gateway::invoke(context, input).await,
        "CreatePipeline" | "create_pipeline" => op_create_pipeline::invoke(context, input).await,
        "CreatePortal" | "create_portal" => op_create_portal::invoke(context, input).await,
        "CreateProject" | "create_project" => op_create_project::invoke(context, input).await,
        "CreateTask" | "create_task" => op_create_task::invoke(context, input).await,
        "CreateWorkspace" | "create_workspace" => op_create_workspace::invoke(context, input).await,
        "DescribeTimeSeries" | "describe_time_series" => op_describe_time_series::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "iotsitewise"))),
    }
}
