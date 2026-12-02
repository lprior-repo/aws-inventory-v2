use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "deadline/op_list_budgets.rs"]
mod op_list_budgets;
#[path = "deadline/op_list_farms.rs"]
mod op_list_farms;
#[path = "deadline/op_list_fleets.rs"]
mod op_list_fleets;
#[path = "deadline/op_list_license_endpoints.rs"]
mod op_list_license_endpoints;
#[path = "deadline/op_list_limits.rs"]
mod op_list_limits;
#[path = "deadline/op_list_monitors.rs"]
mod op_list_monitors;
#[path = "deadline/op_list_queue_environments.rs"]
mod op_list_queue_environments;
#[path = "deadline/op_list_queue_fleet_associations.rs"]
mod op_list_queue_fleet_associations;
#[path = "deadline/op_list_queue_limit_associations.rs"]
mod op_list_queue_limit_associations;
#[path = "deadline/op_list_queues.rs"]
mod op_list_queues;
#[path = "deadline/op_list_storage_profiles.rs"]
mod op_list_storage_profiles;
#[path = "deadline/op_list_volumes.rs"]
mod op_list_volumes;

fn client(context: &Context) -> Result<aws_sdk_deadline::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_deadline::Client>("aws_sdk_deadline", context.max_body_bytes(), || {
        let config = aws_sdk_deadline::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_deadline::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListBudgets" | "list_budgets" | "ListFarms" | "list_farms" | "ListFleets" | "list_fleets" | "ListLicenseEndpoints" | "list_license_endpoints" | "ListLimits" | "list_limits" | "ListMonitors" | "list_monitors" | "ListQueueEnvironments" | "list_queue_environments" | "ListQueueFleetAssociations" | "list_queue_fleet_associations" | "ListQueueLimitAssociations" | "list_queue_limit_associations" | "ListQueues" | "list_queues" | "ListStorageProfiles" | "list_storage_profiles" | "ListVolumes" | "list_volumes")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListBudgets" | "list_budgets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_budgets::invoke(context, input)); future.await }
        "ListFarms" | "list_farms" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_farms::invoke(context, input)); future.await }
        "ListFleets" | "list_fleets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_fleets::invoke(context, input)); future.await }
        "ListLicenseEndpoints" | "list_license_endpoints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_license_endpoints::invoke(context, input)); future.await }
        "ListLimits" | "list_limits" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_limits::invoke(context, input)); future.await }
        "ListMonitors" | "list_monitors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_monitors::invoke(context, input)); future.await }
        "ListQueueEnvironments" | "list_queue_environments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_queue_environments::invoke(context, input)); future.await }
        "ListQueueFleetAssociations" | "list_queue_fleet_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_queue_fleet_associations::invoke(context, input)); future.await }
        "ListQueueLimitAssociations" | "list_queue_limit_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_queue_limit_associations::invoke(context, input)); future.await }
        "ListQueues" | "list_queues" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_queues::invoke(context, input)); future.await }
        "ListStorageProfiles" | "list_storage_profiles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_storage_profiles::invoke(context, input)); future.await }
        "ListVolumes" | "list_volumes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_volumes::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "deadline"))),
    }
}
