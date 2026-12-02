use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "elasticsearch_service/op_create_elasticsearch_domain.rs"]
mod op_create_elasticsearch_domain;
#[path = "elasticsearch_service/op_create_outbound_cross_cluster_search_connection.rs"]
mod op_create_outbound_cross_cluster_search_connection;

fn client(context: &Context) -> Result<aws_sdk_elasticsearch::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_elasticsearch::Client>("aws_sdk_elasticsearch", context.max_body_bytes(), || {
        let config = aws_sdk_elasticsearch::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_elasticsearch::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateElasticsearchDomain" | "create_elasticsearch_domain" | "CreateOutboundCrossClusterSearchConnection" | "create_outbound_cross_cluster_search_connection")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateElasticsearchDomain" | "create_elasticsearch_domain" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_elasticsearch_domain::invoke(context, input)); future.await }
        "CreateOutboundCrossClusterSearchConnection" | "create_outbound_cross_cluster_search_connection" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_outbound_cross_cluster_search_connection::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "elasticsearch-service"))),
    }
}
