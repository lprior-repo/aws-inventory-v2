use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "kafka/op_create_channel.rs"]
mod op_create_channel;
#[path = "kafka/op_create_cluster_v2.rs"]
mod op_create_cluster_v2;
#[path = "kafka/op_create_configuration.rs"]
mod op_create_configuration;
#[path = "kafka/op_create_replicator.rs"]
mod op_create_replicator;
#[path = "kafka/op_create_topic.rs"]
mod op_create_topic;
#[path = "kafka/op_update_configuration.rs"]
mod op_update_configuration;

fn client(context: &Context) -> Result<aws_sdk_kafka::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_kafka::Client>("aws_sdk_kafka", context.max_body_bytes(), || {
        let config = aws_sdk_kafka::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_kafka::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateChannel" | "create_channel" | "CreateClusterV2" | "create_cluster_v2" | "CreateConfiguration" | "create_configuration" | "CreateReplicator" | "create_replicator" | "CreateTopic" | "create_topic" | "UpdateConfiguration" | "update_configuration")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateChannel" | "create_channel" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_channel::invoke(context, input)); future.await }
        "CreateClusterV2" | "create_cluster_v2" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_cluster_v2::invoke(context, input)); future.await }
        "CreateConfiguration" | "create_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_configuration::invoke(context, input)); future.await }
        "CreateReplicator" | "create_replicator" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_replicator::invoke(context, input)); future.await }
        "CreateTopic" | "create_topic" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_topic::invoke(context, input)); future.await }
        "UpdateConfiguration" | "update_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_update_configuration::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "kafka"))),
    }
}
