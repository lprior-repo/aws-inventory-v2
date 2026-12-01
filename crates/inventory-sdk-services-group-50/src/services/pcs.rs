use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "pcs/op_list_clusters.rs"]
mod op_list_clusters;
#[path = "pcs/op_list_compute_node_groups.rs"]
mod op_list_compute_node_groups;
#[path = "pcs/op_list_queues.rs"]
mod op_list_queues;

fn client(context: &Context) -> Result<aws_sdk_pcs::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_pcs::Client>("aws_sdk_pcs", context.max_body_bytes(), || {
        let config = aws_sdk_pcs::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_pcs::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListClusters" | "list_clusters" => true,
        "ListComputeNodeGroups" | "list_compute_node_groups" => true,
        "ListQueues" | "list_queues" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListClusters" | "list_clusters" => op_list_clusters::invoke(context, input).await,
        "ListComputeNodeGroups" | "list_compute_node_groups" => op_list_compute_node_groups::invoke(context, input).await,
        "ListQueues" | "list_queues" => op_list_queues::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "pcs"))),
    }
}
