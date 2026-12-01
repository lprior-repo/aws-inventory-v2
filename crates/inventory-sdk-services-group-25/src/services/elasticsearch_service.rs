use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "elasticsearch_service/op_describe_inbound_cross_cluster_search_connections.rs"]
mod op_describe_inbound_cross_cluster_search_connections;
#[path = "elasticsearch_service/op_describe_outbound_cross_cluster_search_connections.rs"]
mod op_describe_outbound_cross_cluster_search_connections;
#[path = "elasticsearch_service/op_describe_packages.rs"]
mod op_describe_packages;
#[path = "elasticsearch_service/op_describe_reserved_elasticsearch_instances.rs"]
mod op_describe_reserved_elasticsearch_instances;
#[path = "elasticsearch_service/op_list_domain_names.rs"]
mod op_list_domain_names;
#[path = "elasticsearch_service/op_list_vpc_endpoints.rs"]
mod op_list_vpc_endpoints;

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
    match operation {
        "DescribeInboundCrossClusterSearchConnections" | "describe_inbound_cross_cluster_search_connections" => true,
        "DescribeOutboundCrossClusterSearchConnections" | "describe_outbound_cross_cluster_search_connections" => true,
        "DescribePackages" | "describe_packages" => true,
        "DescribeReservedElasticsearchInstances" | "describe_reserved_elasticsearch_instances" => true,
        "ListDomainNames" | "list_domain_names" => true,
        "ListVpcEndpoints" | "list_vpc_endpoints" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeInboundCrossClusterSearchConnections" | "describe_inbound_cross_cluster_search_connections" => op_describe_inbound_cross_cluster_search_connections::invoke(context, input).await,
        "DescribeOutboundCrossClusterSearchConnections" | "describe_outbound_cross_cluster_search_connections" => op_describe_outbound_cross_cluster_search_connections::invoke(context, input).await,
        "DescribePackages" | "describe_packages" => op_describe_packages::invoke(context, input).await,
        "DescribeReservedElasticsearchInstances" | "describe_reserved_elasticsearch_instances" => op_describe_reserved_elasticsearch_instances::invoke(context, input).await,
        "ListDomainNames" | "list_domain_names" => op_list_domain_names::invoke(context, input).await,
        "ListVpcEndpoints" | "list_vpc_endpoints" => op_list_vpc_endpoints::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "elasticsearch-service"))),
    }
}
