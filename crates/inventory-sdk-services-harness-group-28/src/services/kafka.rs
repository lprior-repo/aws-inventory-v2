use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "CreateChannel" | "create_channel" => true,
        "CreateClusterV2" | "create_cluster_v2" => true,
        "CreateConfiguration" | "create_configuration" => true,
        "CreateReplicator" | "create_replicator" => true,
        "CreateTopic" | "create_topic" => true,
        "UpdateConfiguration" | "update_configuration" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateChannel" | "create_channel" => op_create_channel::invoke(context, input).await,
        "CreateClusterV2" | "create_cluster_v2" => op_create_cluster_v2::invoke(context, input).await,
        "CreateConfiguration" | "create_configuration" => op_create_configuration::invoke(context, input).await,
        "CreateReplicator" | "create_replicator" => op_create_replicator::invoke(context, input).await,
        "CreateTopic" | "create_topic" => op_create_topic::invoke(context, input).await,
        "UpdateConfiguration" | "update_configuration" => op_update_configuration::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "kafka"))),
    }
}
