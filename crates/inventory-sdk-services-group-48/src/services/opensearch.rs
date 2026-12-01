use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "opensearch/op_list_applications.rs"]
mod op_list_applications;
#[path = "opensearch/op_list_direct_query_data_sources.rs"]
mod op_list_direct_query_data_sources;
#[path = "opensearch/op_list_domain_names.rs"]
mod op_list_domain_names;
#[path = "opensearch/op_list_vpc_endpoints.rs"]
mod op_list_vpc_endpoints;

fn client(context: &Context) -> Result<aws_sdk_opensearch::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_opensearch::Client>("aws_sdk_opensearch", context.max_body_bytes(), || {
        let config = aws_sdk_opensearch::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_opensearch::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListApplications" | "list_applications" => true,
        "ListDirectQueryDataSources" | "list_direct_query_data_sources" => true,
        "ListDomainNames" | "list_domain_names" => true,
        "ListVpcEndpoints" | "list_vpc_endpoints" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListApplications" | "list_applications" => op_list_applications::invoke(context, input).await,
        "ListDirectQueryDataSources" | "list_direct_query_data_sources" => op_list_direct_query_data_sources::invoke(context, input).await,
        "ListDomainNames" | "list_domain_names" => op_list_domain_names::invoke(context, input).await,
        "ListVpcEndpoints" | "list_vpc_endpoints" => op_list_vpc_endpoints::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "opensearch"))),
    }
}
