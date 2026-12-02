use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "ListAccessPolicies" | "list_access_policies" | "ListApplications" | "list_applications" | "ListAssetModelCompositeModels" | "list_asset_model_composite_models" | "ListAssetModelProperties" | "list_asset_model_properties" | "ListAssetModels" | "list_asset_models" | "ListAssetProperties" | "list_asset_properties" | "ListAssets" | "list_assets" | "ListComputationModels" | "list_computation_models" | "ListDashboards" | "list_dashboards" | "ListDatasets" | "list_datasets" | "ListGateways" | "list_gateways" | "ListPipelines" | "list_pipelines" | "ListPortals" | "list_portals" | "ListProjects" | "list_projects" | "ListTasks" | "list_tasks" | "ListTimeSeries" | "list_time_series" | "ListWorkspaces" | "list_workspaces")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAccessPolicies" | "list_access_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_access_policies::invoke(context, input)); future.await }
        "ListApplications" | "list_applications" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_applications::invoke(context, input)); future.await }
        "ListAssetModelCompositeModels" | "list_asset_model_composite_models" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_asset_model_composite_models::invoke(context, input)); future.await }
        "ListAssetModelProperties" | "list_asset_model_properties" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_asset_model_properties::invoke(context, input)); future.await }
        "ListAssetModels" | "list_asset_models" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_asset_models::invoke(context, input)); future.await }
        "ListAssetProperties" | "list_asset_properties" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_asset_properties::invoke(context, input)); future.await }
        "ListAssets" | "list_assets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_assets::invoke(context, input)); future.await }
        "ListComputationModels" | "list_computation_models" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_computation_models::invoke(context, input)); future.await }
        "ListDashboards" | "list_dashboards" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_dashboards::invoke(context, input)); future.await }
        "ListDatasets" | "list_datasets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_datasets::invoke(context, input)); future.await }
        "ListGateways" | "list_gateways" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_gateways::invoke(context, input)); future.await }
        "ListPipelines" | "list_pipelines" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_pipelines::invoke(context, input)); future.await }
        "ListPortals" | "list_portals" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_portals::invoke(context, input)); future.await }
        "ListProjects" | "list_projects" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_projects::invoke(context, input)); future.await }
        "ListTasks" | "list_tasks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tasks::invoke(context, input)); future.await }
        "ListTimeSeries" | "list_time_series" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_time_series::invoke(context, input)); future.await }
        "ListWorkspaces" | "list_workspaces" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_workspaces::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "iotsitewise"))),
    }
}
