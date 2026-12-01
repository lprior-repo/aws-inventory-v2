use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "CreateDBCluster" | "create_db_cluster" => true,
        "CreateDBClusterParameterGroup" | "create_db_cluster_parameter_group" => true,
        "CreateEventSubscription" | "create_event_subscription" => true,
        "CreateGlobalCluster" | "create_global_cluster" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateDBCluster" | "create_db_cluster" => op_create_db_cluster::invoke(context, input).await,
        "CreateDBClusterParameterGroup" | "create_db_cluster_parameter_group" => op_create_db_cluster_parameter_group::invoke(context, input).await,
        "CreateEventSubscription" | "create_event_subscription" => op_create_event_subscription::invoke(context, input).await,
        "CreateGlobalCluster" | "create_global_cluster" => op_create_global_cluster::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "neptune"))),
    }
}
