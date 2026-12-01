use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "opensearch/op_add_direct_query_data_source.rs"]
mod op_add_direct_query_data_source;
#[path = "opensearch/op_create_application.rs"]
mod op_create_application;
#[path = "opensearch/op_create_domain.rs"]
mod op_create_domain;
#[path = "opensearch/op_create_vpc_endpoint.rs"]
mod op_create_vpc_endpoint;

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
        "AddDirectQueryDataSource" | "add_direct_query_data_source" => true,
        "CreateApplication" | "create_application" => true,
        "CreateDomain" | "create_domain" => true,
        "CreateVpcEndpoint" | "create_vpc_endpoint" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "AddDirectQueryDataSource" | "add_direct_query_data_source" => op_add_direct_query_data_source::invoke(context, input).await,
        "CreateApplication" | "create_application" => op_create_application::invoke(context, input).await,
        "CreateDomain" | "create_domain" => op_create_domain::invoke(context, input).await,
        "CreateVpcEndpoint" | "create_vpc_endpoint" => op_create_vpc_endpoint::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "opensearch"))),
    }
}
