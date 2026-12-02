use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "schemas/op_create_discoverer.rs"]
mod op_create_discoverer;
#[path = "schemas/op_create_registry.rs"]
mod op_create_registry;
#[path = "schemas/op_create_schema.rs"]
mod op_create_schema;

fn client(context: &Context) -> Result<aws_sdk_schemas::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_schemas::Client>("aws_sdk_schemas", context.max_body_bytes(), || {
        let config = aws_sdk_schemas::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_schemas::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateDiscoverer" | "create_discoverer" | "CreateRegistry" | "create_registry" | "CreateSchema" | "create_schema")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateDiscoverer" | "create_discoverer" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_discoverer::invoke(context, input)); future.await }
        "CreateRegistry" | "create_registry" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_registry::invoke(context, input)); future.await }
        "CreateSchema" | "create_schema" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_schema::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "schemas"))),
    }
}
