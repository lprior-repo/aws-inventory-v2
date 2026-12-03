use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_create_capacity_provider;
mod op_create_cluster;
mod op_create_daemon;
mod op_create_service;
mod op_register_daemon_task_definition;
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
    matches!(operation, "CreateCapacityProvider" | "create_capacity_provider" | "CreateCluster" | "create_cluster" | "CreateDaemon" | "create_daemon" | "CreateService" | "create_service" | "RegisterDaemonTaskDefinition" | "register_daemon_task_definition" | "RegisterTaskDefinition" | "register_task_definition")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateCapacityProvider" | "create_capacity_provider" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_capacity_provider::invoke(context, input)); future.await }
        "CreateCluster" | "create_cluster" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_cluster::invoke(context, input)); future.await }
        "CreateDaemon" | "create_daemon" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_daemon::invoke(context, input)); future.await }
        "CreateService" | "create_service" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_service::invoke(context, input)); future.await }
        "RegisterDaemonTaskDefinition" | "register_daemon_task_definition" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_register_daemon_task_definition::invoke(context, input)); future.await }
        "RegisterTaskDefinition" | "register_task_definition" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_register_task_definition::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ecs"))),
    }
}
