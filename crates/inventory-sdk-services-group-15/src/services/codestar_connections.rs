use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "codestar_connections/op_get_connection.rs"]
mod op_get_connection;
#[path = "codestar_connections/op_get_repository_link.rs"]
mod op_get_repository_link;
#[path = "codestar_connections/op_list_connections.rs"]
mod op_list_connections;
#[path = "codestar_connections/op_list_hosts.rs"]
mod op_list_hosts;
#[path = "codestar_connections/op_list_repository_links.rs"]
mod op_list_repository_links;

fn client(context: &Context) -> Result<aws_sdk_codestarconnections::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_codestarconnections::Client>("aws_sdk_codestarconnections", context.max_body_bytes(), || {
        let config = aws_sdk_codestarconnections::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_codestarconnections::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "GetConnection" | "get_connection" => true,
        "GetRepositoryLink" | "get_repository_link" => true,
        "ListConnections" | "list_connections" => true,
        "ListHosts" | "list_hosts" => true,
        "ListRepositoryLinks" | "list_repository_links" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetConnection" | "get_connection" => op_get_connection::invoke(context, input).await,
        "GetRepositoryLink" | "get_repository_link" => op_get_repository_link::invoke(context, input).await,
        "ListConnections" | "list_connections" => op_list_connections::invoke(context, input).await,
        "ListHosts" | "list_hosts" => op_list_hosts::invoke(context, input).await,
        "ListRepositoryLinks" | "list_repository_links" => op_list_repository_links::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "codestar-connections"))),
    }
}
