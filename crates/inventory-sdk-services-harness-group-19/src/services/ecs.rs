use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "ecs/op_create_capacity_provider.rs"]
mod op_create_capacity_provider;
#[path = "ecs/op_create_cluster.rs"]
mod op_create_cluster;
#[path = "ecs/op_create_daemon.rs"]
mod op_create_daemon;
#[path = "ecs/op_create_service.rs"]
mod op_create_service;
#[path = "ecs/op_register_daemon_task_definition.rs"]
mod op_register_daemon_task_definition;
#[path = "ecs/op_register_task_definition.rs"]
mod op_register_task_definition;

fn client(context: &Context) -> Result<aws_sdk_ecs::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_ecs::Client>("aws_sdk_ecs", context.max_body_bytes(), || {
        let config = aws_sdk_ecs::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_ecs::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateCapacityProvider" | "create_capacity_provider" => true,
        "CreateCluster" | "create_cluster" => true,
        "CreateDaemon" | "create_daemon" => true,
        "CreateService" | "create_service" => true,
        "RegisterDaemonTaskDefinition" | "register_daemon_task_definition" => true,
        "RegisterTaskDefinition" | "register_task_definition" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateCapacityProvider" | "create_capacity_provider" => op_create_capacity_provider::invoke(context, input).await,
        "CreateCluster" | "create_cluster" => op_create_cluster::invoke(context, input).await,
        "CreateDaemon" | "create_daemon" => op_create_daemon::invoke(context, input).await,
        "CreateService" | "create_service" => op_create_service::invoke(context, input).await,
        "RegisterDaemonTaskDefinition" | "register_daemon_task_definition" => op_register_daemon_task_definition::invoke(context, input).await,
        "RegisterTaskDefinition" | "register_task_definition" => op_register_task_definition::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ecs"))),
    }
}
