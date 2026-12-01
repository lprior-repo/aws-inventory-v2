use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "appsync/op_get_api.rs"]
mod op_get_api;
#[path = "appsync/op_get_domain_name.rs"]
mod op_get_domain_name;
#[path = "appsync/op_get_graphql_api.rs"]
mod op_get_graphql_api;
#[path = "appsync/op_list_apis.rs"]
mod op_list_apis;
#[path = "appsync/op_list_channel_namespaces.rs"]
mod op_list_channel_namespaces;
#[path = "appsync/op_list_data_sources.rs"]
mod op_list_data_sources;
#[path = "appsync/op_list_domain_names.rs"]
mod op_list_domain_names;
#[path = "appsync/op_list_functions.rs"]
mod op_list_functions;
#[path = "appsync/op_list_graphql_apis.rs"]
mod op_list_graphql_apis;
#[path = "appsync/op_list_resolvers.rs"]
mod op_list_resolvers;
#[path = "appsync/op_list_types.rs"]
mod op_list_types;

fn client(context: &Context) -> Result<aws_sdk_appsync::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_appsync::Client>("aws_sdk_appsync", context.max_body_bytes(), || {
        let config = aws_sdk_appsync::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_appsync::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "GetApi" | "get_api" => true,
        "GetDomainName" | "get_domain_name" => true,
        "GetGraphqlApi" | "get_graphql_api" => true,
        "ListApis" | "list_apis" => true,
        "ListChannelNamespaces" | "list_channel_namespaces" => true,
        "ListDataSources" | "list_data_sources" => true,
        "ListDomainNames" | "list_domain_names" => true,
        "ListFunctions" | "list_functions" => true,
        "ListGraphqlApis" | "list_graphql_apis" => true,
        "ListResolvers" | "list_resolvers" => true,
        "ListTypes" | "list_types" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetApi" | "get_api" => op_get_api::invoke(context, input).await,
        "GetDomainName" | "get_domain_name" => op_get_domain_name::invoke(context, input).await,
        "GetGraphqlApi" | "get_graphql_api" => op_get_graphql_api::invoke(context, input).await,
        "ListApis" | "list_apis" => op_list_apis::invoke(context, input).await,
        "ListChannelNamespaces" | "list_channel_namespaces" => op_list_channel_namespaces::invoke(context, input).await,
        "ListDataSources" | "list_data_sources" => op_list_data_sources::invoke(context, input).await,
        "ListDomainNames" | "list_domain_names" => op_list_domain_names::invoke(context, input).await,
        "ListFunctions" | "list_functions" => op_list_functions::invoke(context, input).await,
        "ListGraphqlApis" | "list_graphql_apis" => op_list_graphql_apis::invoke(context, input).await,
        "ListResolvers" | "list_resolvers" => op_list_resolvers::invoke(context, input).await,
        "ListTypes" | "list_types" => op_list_types::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "appsync"))),
    }
}
