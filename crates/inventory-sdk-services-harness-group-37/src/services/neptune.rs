use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "neptune/op_create_db_cluster.rs"]
mod op_create_db_cluster;
#[path = "neptune/op_create_db_cluster_parameter_group.rs"]
mod op_create_db_cluster_parameter_group;
#[path = "neptune/op_create_event_subscription.rs"]
mod op_create_event_subscription;
#[path = "neptune/op_create_global_cluster.rs"]
mod op_create_global_cluster;

fn client(context: &Context) -> Result<aws_sdk_neptune::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_neptune::Client>("aws_sdk_neptune", context.max_body_bytes(), || {
        let config = aws_sdk_neptune::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_neptune::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateDBCluster" | "create_db_cluster" | "CreateDBClusterParameterGroup" | "create_db_cluster_parameter_group" | "CreateEventSubscription" | "create_event_subscription" | "CreateGlobalCluster" | "create_global_cluster")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateDBCluster" | "create_db_cluster" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_db_cluster::invoke(context, input)); future.await }
        "CreateDBClusterParameterGroup" | "create_db_cluster_parameter_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_db_cluster_parameter_group::invoke(context, input)); future.await }
        "CreateEventSubscription" | "create_event_subscription" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_event_subscription::invoke(context, input)); future.await }
        "CreateGlobalCluster" | "create_global_cluster" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_global_cluster::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "neptune"))),
    }
}
