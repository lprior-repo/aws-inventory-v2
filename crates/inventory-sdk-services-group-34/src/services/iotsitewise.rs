use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "iotsitewise/op_list_access_policies.rs"]
mod op_list_access_policies;
#[path = "iotsitewise/op_list_applications.rs"]
mod op_list_applications;
#[path = "iotsitewise/op_list_asset_model_composite_models.rs"]
mod op_list_asset_model_composite_models;
#[path = "iotsitewise/op_list_asset_model_properties.rs"]
mod op_list_asset_model_properties;
#[path = "iotsitewise/op_list_asset_models.rs"]
mod op_list_asset_models;
#[path = "iotsitewise/op_list_asset_properties.rs"]
mod op_list_asset_properties;
#[path = "iotsitewise/op_list_assets.rs"]
mod op_list_assets;
#[path = "iotsitewise/op_list_computation_models.rs"]
mod op_list_computation_models;
#[path = "iotsitewise/op_list_dashboards.rs"]
mod op_list_dashboards;
#[path = "iotsitewise/op_list_datasets.rs"]
mod op_list_datasets;
#[path = "iotsitewise/op_list_gateways.rs"]
mod op_list_gateways;
#[path = "iotsitewise/op_list_pipelines.rs"]
mod op_list_pipelines;
#[path = "iotsitewise/op_list_portals.rs"]
mod op_list_portals;
#[path = "iotsitewise/op_list_projects.rs"]
mod op_list_projects;
#[path = "iotsitewise/op_list_tasks.rs"]
mod op_list_tasks;
#[path = "iotsitewise/op_list_time_series.rs"]
mod op_list_time_series;
#[path = "iotsitewise/op_list_workspaces.rs"]
mod op_list_workspaces;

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
        "ListAccessPolicies" | "list_access_policies" => true,
        "ListApplications" | "list_applications" => true,
        "ListAssetModelCompositeModels" | "list_asset_model_composite_models" => true,
        "ListAssetModelProperties" | "list_asset_model_properties" => true,
        "ListAssetModels" | "list_asset_models" => true,
        "ListAssetProperties" | "list_asset_properties" => true,
        "ListAssets" | "list_assets" => true,
        "ListComputationModels" | "list_computation_models" => true,
        "ListDashboards" | "list_dashboards" => true,
        "ListDatasets" | "list_datasets" => true,
        "ListGateways" | "list_gateways" => true,
        "ListPipelines" | "list_pipelines" => true,
        "ListPortals" | "list_portals" => true,
        "ListProjects" | "list_projects" => true,
        "ListTasks" | "list_tasks" => true,
        "ListTimeSeries" | "list_time_series" => true,
        "ListWorkspaces" | "list_workspaces" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAccessPolicies" | "list_access_policies" => op_list_access_policies::invoke(context, input).await,
        "ListApplications" | "list_applications" => op_list_applications::invoke(context, input).await,
        "ListAssetModelCompositeModels" | "list_asset_model_composite_models" => op_list_asset_model_composite_models::invoke(context, input).await,
        "ListAssetModelProperties" | "list_asset_model_properties" => op_list_asset_model_properties::invoke(context, input).await,
        "ListAssetModels" | "list_asset_models" => op_list_asset_models::invoke(context, input).await,
        "ListAssetProperties" | "list_asset_properties" => op_list_asset_properties::invoke(context, input).await,
        "ListAssets" | "list_assets" => op_list_assets::invoke(context, input).await,
        "ListComputationModels" | "list_computation_models" => op_list_computation_models::invoke(context, input).await,
        "ListDashboards" | "list_dashboards" => op_list_dashboards::invoke(context, input).await,
        "ListDatasets" | "list_datasets" => op_list_datasets::invoke(context, input).await,
        "ListGateways" | "list_gateways" => op_list_gateways::invoke(context, input).await,
        "ListPipelines" | "list_pipelines" => op_list_pipelines::invoke(context, input).await,
        "ListPortals" | "list_portals" => op_list_portals::invoke(context, input).await,
        "ListProjects" | "list_projects" => op_list_projects::invoke(context, input).await,
        "ListTasks" | "list_tasks" => op_list_tasks::invoke(context, input).await,
        "ListTimeSeries" | "list_time_series" => op_list_time_series::invoke(context, input).await,
        "ListWorkspaces" | "list_workspaces" => op_list_workspaces::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "iotsitewise"))),
    }
}
