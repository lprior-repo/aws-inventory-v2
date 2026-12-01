use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "kafka/op_list_channels.rs"]
mod op_list_channels;
#[path = "kafka/op_list_client_vpc_connections.rs"]
mod op_list_client_vpc_connections;
#[path = "kafka/op_list_cluster_operations_v2.rs"]
mod op_list_cluster_operations_v2;
#[path = "kafka/op_list_clusters_v2.rs"]
mod op_list_clusters_v2;
#[path = "kafka/op_list_configuration_revisions.rs"]
mod op_list_configuration_revisions;
#[path = "kafka/op_list_configurations.rs"]
mod op_list_configurations;
#[path = "kafka/op_list_replicators.rs"]
mod op_list_replicators;
#[path = "kafka/op_list_topics.rs"]
mod op_list_topics;
#[path = "kafka/op_list_vpc_connections.rs"]
mod op_list_vpc_connections;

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
        "ListChannels" | "list_channels" => true,
        "ListClientVpcConnections" | "list_client_vpc_connections" => true,
        "ListClusterOperationsV2" | "list_cluster_operations_v2" => true,
        "ListClustersV2" | "list_clusters_v2" => true,
        "ListConfigurationRevisions" | "list_configuration_revisions" => true,
        "ListConfigurations" | "list_configurations" => true,
        "ListReplicators" | "list_replicators" => true,
        "ListTopics" | "list_topics" => true,
        "ListVpcConnections" | "list_vpc_connections" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListChannels" | "list_channels" => op_list_channels::invoke(context, input).await,
        "ListClientVpcConnections" | "list_client_vpc_connections" => op_list_client_vpc_connections::invoke(context, input).await,
        "ListClusterOperationsV2" | "list_cluster_operations_v2" => op_list_cluster_operations_v2::invoke(context, input).await,
        "ListClustersV2" | "list_clusters_v2" => op_list_clusters_v2::invoke(context, input).await,
        "ListConfigurationRevisions" | "list_configuration_revisions" => op_list_configuration_revisions::invoke(context, input).await,
        "ListConfigurations" | "list_configurations" => op_list_configurations::invoke(context, input).await,
        "ListReplicators" | "list_replicators" => op_list_replicators::invoke(context, input).await,
        "ListTopics" | "list_topics" => op_list_topics::invoke(context, input).await,
        "ListVpcConnections" | "list_vpc_connections" => op_list_vpc_connections::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "kafka"))),
    }
}
