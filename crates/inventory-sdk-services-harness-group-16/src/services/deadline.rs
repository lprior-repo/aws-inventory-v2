use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "CreateBudget" | "create_budget" | "CreateFarm" | "create_farm" | "CreateFleet" | "create_fleet" | "CreateLimit" | "create_limit" | "CreateQueue" | "create_queue" | "CreateQueueFleetAssociation" | "create_queue_fleet_association" | "CreateQueueLimitAssociation" | "create_queue_limit_association" | "CreateStorageProfile" | "create_storage_profile" | "GetFarm" | "get_farm" | "GetQueue" | "get_queue")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateBudget" | "create_budget" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_budget::invoke(context, input)); future.await }
        "CreateFarm" | "create_farm" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_farm::invoke(context, input)); future.await }
        "CreateFleet" | "create_fleet" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_fleet::invoke(context, input)); future.await }
        "CreateLimit" | "create_limit" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_limit::invoke(context, input)); future.await }
        "CreateQueue" | "create_queue" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_queue::invoke(context, input)); future.await }
        "CreateQueueFleetAssociation" | "create_queue_fleet_association" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_queue_fleet_association::invoke(context, input)); future.await }
        "CreateQueueLimitAssociation" | "create_queue_limit_association" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_queue_limit_association::invoke(context, input)); future.await }
        "CreateStorageProfile" | "create_storage_profile" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_storage_profile::invoke(context, input)); future.await }
        "GetFarm" | "get_farm" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_farm::invoke(context, input)); future.await }
        "GetQueue" | "get_queue" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_queue::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "deadline"))),
    }
}
