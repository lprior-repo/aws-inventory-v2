use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "ListBudgets" | "list_budgets" => true,
        "ListFarms" | "list_farms" => true,
        "ListFleets" | "list_fleets" => true,
        "ListLicenseEndpoints" | "list_license_endpoints" => true,
        "ListLimits" | "list_limits" => true,
        "ListMonitors" | "list_monitors" => true,
        "ListQueueEnvironments" | "list_queue_environments" => true,
        "ListQueueFleetAssociations" | "list_queue_fleet_associations" => true,
        "ListQueueLimitAssociations" | "list_queue_limit_associations" => true,
        "ListQueues" | "list_queues" => true,
        "ListStorageProfiles" | "list_storage_profiles" => true,
        "ListVolumes" | "list_volumes" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListBudgets" | "list_budgets" => op_list_budgets::invoke(context, input).await,
        "ListFarms" | "list_farms" => op_list_farms::invoke(context, input).await,
        "ListFleets" | "list_fleets" => op_list_fleets::invoke(context, input).await,
        "ListLicenseEndpoints" | "list_license_endpoints" => op_list_license_endpoints::invoke(context, input).await,
        "ListLimits" | "list_limits" => op_list_limits::invoke(context, input).await,
        "ListMonitors" | "list_monitors" => op_list_monitors::invoke(context, input).await,
        "ListQueueEnvironments" | "list_queue_environments" => op_list_queue_environments::invoke(context, input).await,
        "ListQueueFleetAssociations" | "list_queue_fleet_associations" => op_list_queue_fleet_associations::invoke(context, input).await,
        "ListQueueLimitAssociations" | "list_queue_limit_associations" => op_list_queue_limit_associations::invoke(context, input).await,
        "ListQueues" | "list_queues" => op_list_queues::invoke(context, input).await,
        "ListStorageProfiles" | "list_storage_profiles" => op_list_storage_profiles::invoke(context, input).await,
        "ListVolumes" | "list_volumes" => op_list_volumes::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "deadline"))),
    }
}
