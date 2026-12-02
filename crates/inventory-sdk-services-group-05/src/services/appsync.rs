use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "GetApi" | "get_api" | "GetDomainName" | "get_domain_name" | "GetGraphqlApi" | "get_graphql_api" | "ListApis" | "list_apis" | "ListChannelNamespaces" | "list_channel_namespaces" | "ListDataSources" | "list_data_sources" | "ListDomainNames" | "list_domain_names" | "ListFunctions" | "list_functions" | "ListGraphqlApis" | "list_graphql_apis" | "ListResolvers" | "list_resolvers" | "ListTypes" | "list_types")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetApi" | "get_api" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_api::invoke(context, input)); future.await }
        "GetDomainName" | "get_domain_name" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_domain_name::invoke(context, input)); future.await }
        "GetGraphqlApi" | "get_graphql_api" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_graphql_api::invoke(context, input)); future.await }
        "ListApis" | "list_apis" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_apis::invoke(context, input)); future.await }
        "ListChannelNamespaces" | "list_channel_namespaces" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_channel_namespaces::invoke(context, input)); future.await }
        "ListDataSources" | "list_data_sources" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_data_sources::invoke(context, input)); future.await }
        "ListDomainNames" | "list_domain_names" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_domain_names::invoke(context, input)); future.await }
        "ListFunctions" | "list_functions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_functions::invoke(context, input)); future.await }
        "ListGraphqlApis" | "list_graphql_apis" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_graphql_apis::invoke(context, input)); future.await }
        "ListResolvers" | "list_resolvers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resolvers::invoke(context, input)); future.await }
        "ListTypes" | "list_types" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_types::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "appsync"))),
    }
}
