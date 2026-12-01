use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "dsql/op_list_clusters.rs"]
mod op_list_clusters;
#[path = "dsql/op_list_streams.rs"]
mod op_list_streams;

fn client(context: &Context) -> Result<aws_sdk_dsql::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_dsql::Client>("aws_sdk_dsql", context.max_body_bytes(), || {
        let config = aws_sdk_dsql::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_dsql::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListClusters" | "list_clusters" => true,
        "ListStreams" | "list_streams" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListClusters" | "list_clusters" => op_list_clusters::invoke(context, input).await,
        "ListStreams" | "list_streams" => op_list_streams::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "dsql"))),
    }
}
