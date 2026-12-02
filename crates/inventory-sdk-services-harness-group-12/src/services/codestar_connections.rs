use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "codestar_connections/op_create_connection.rs"]
mod op_create_connection;
#[path = "codestar_connections/op_create_host.rs"]
mod op_create_host;
#[path = "codestar_connections/op_create_repository_link.rs"]
mod op_create_repository_link;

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
    matches!(operation, "CreateConnection" | "create_connection" | "CreateHost" | "create_host" | "CreateRepositoryLink" | "create_repository_link")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateConnection" | "create_connection" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_connection::invoke(context, input)); future.await }
        "CreateHost" | "create_host" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_host::invoke(context, input)); future.await }
        "CreateRepositoryLink" | "create_repository_link" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_repository_link::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "codestar-connections"))),
    }
}
