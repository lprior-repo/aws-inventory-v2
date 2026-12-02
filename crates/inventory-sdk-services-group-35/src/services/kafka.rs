use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "ListChannels" | "list_channels" | "ListClientVpcConnections" | "list_client_vpc_connections" | "ListClusterOperationsV2" | "list_cluster_operations_v2" | "ListClustersV2" | "list_clusters_v2" | "ListConfigurationRevisions" | "list_configuration_revisions" | "ListConfigurations" | "list_configurations" | "ListReplicators" | "list_replicators" | "ListTopics" | "list_topics" | "ListVpcConnections" | "list_vpc_connections")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListChannels" | "list_channels" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_channels::invoke(context, input)); future.await }
        "ListClientVpcConnections" | "list_client_vpc_connections" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_client_vpc_connections::invoke(context, input)); future.await }
        "ListClusterOperationsV2" | "list_cluster_operations_v2" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_cluster_operations_v2::invoke(context, input)); future.await }
        "ListClustersV2" | "list_clusters_v2" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_clusters_v2::invoke(context, input)); future.await }
        "ListConfigurationRevisions" | "list_configuration_revisions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_configuration_revisions::invoke(context, input)); future.await }
        "ListConfigurations" | "list_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_configurations::invoke(context, input)); future.await }
        "ListReplicators" | "list_replicators" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_replicators::invoke(context, input)); future.await }
        "ListTopics" | "list_topics" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_topics::invoke(context, input)); future.await }
        "ListVpcConnections" | "list_vpc_connections" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_vpc_connections::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "kafka"))),
    }
}
