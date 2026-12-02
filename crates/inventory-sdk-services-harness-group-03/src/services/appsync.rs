use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "appsync/op_create_api.rs"]
mod op_create_api;
#[path = "appsync/op_create_channel_namespace.rs"]
mod op_create_channel_namespace;
#[path = "appsync/op_create_domain_name.rs"]
mod op_create_domain_name;
#[path = "appsync/op_create_graphql_api.rs"]
mod op_create_graphql_api;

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
    matches!(operation, "CreateApi" | "create_api" | "CreateChannelNamespace" | "create_channel_namespace" | "CreateDomainName" | "create_domain_name" | "CreateGraphqlApi" | "create_graphql_api")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateApi" | "create_api" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_api::invoke(context, input)); future.await }
        "CreateChannelNamespace" | "create_channel_namespace" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_channel_namespace::invoke(context, input)); future.await }
        "CreateDomainName" | "create_domain_name" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_domain_name::invoke(context, input)); future.await }
        "CreateGraphqlApi" | "create_graphql_api" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_graphql_api::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "appsync"))),
    }
}
