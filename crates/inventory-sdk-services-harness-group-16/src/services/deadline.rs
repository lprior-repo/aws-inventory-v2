use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "deadline/op_create_budget.rs"]
mod op_create_budget;
#[path = "deadline/op_create_farm.rs"]
mod op_create_farm;
#[path = "deadline/op_create_fleet.rs"]
mod op_create_fleet;
#[path = "deadline/op_create_limit.rs"]
mod op_create_limit;
#[path = "deadline/op_create_queue.rs"]
mod op_create_queue;
#[path = "deadline/op_create_queue_fleet_association.rs"]
mod op_create_queue_fleet_association;
#[path = "deadline/op_create_queue_limit_association.rs"]
mod op_create_queue_limit_association;
#[path = "deadline/op_create_storage_profile.rs"]
mod op_create_storage_profile;
#[path = "deadline/op_get_farm.rs"]
mod op_get_farm;
#[path = "deadline/op_get_queue.rs"]
mod op_get_queue;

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
        "CreateBudget" | "create_budget" => true,
        "CreateFarm" | "create_farm" => true,
        "CreateFleet" | "create_fleet" => true,
        "CreateLimit" | "create_limit" => true,
        "CreateQueue" | "create_queue" => true,
        "CreateQueueFleetAssociation" | "create_queue_fleet_association" => true,
        "CreateQueueLimitAssociation" | "create_queue_limit_association" => true,
        "CreateStorageProfile" | "create_storage_profile" => true,
        "GetFarm" | "get_farm" => true,
        "GetQueue" | "get_queue" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateBudget" | "create_budget" => op_create_budget::invoke(context, input).await,
        "CreateFarm" | "create_farm" => op_create_farm::invoke(context, input).await,
        "CreateFleet" | "create_fleet" => op_create_fleet::invoke(context, input).await,
        "CreateLimit" | "create_limit" => op_create_limit::invoke(context, input).await,
        "CreateQueue" | "create_queue" => op_create_queue::invoke(context, input).await,
        "CreateQueueFleetAssociation" | "create_queue_fleet_association" => op_create_queue_fleet_association::invoke(context, input).await,
        "CreateQueueLimitAssociation" | "create_queue_limit_association" => op_create_queue_limit_association::invoke(context, input).await,
        "CreateStorageProfile" | "create_storage_profile" => op_create_storage_profile::invoke(context, input).await,
        "GetFarm" | "get_farm" => op_get_farm::invoke(context, input).await,
        "GetQueue" | "get_queue" => op_get_queue::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "deadline"))),
    }
}
