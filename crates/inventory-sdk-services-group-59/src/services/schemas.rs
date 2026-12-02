use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "schemas/op_list_discoverers.rs"]
mod op_list_discoverers;
#[path = "schemas/op_list_registries.rs"]
mod op_list_registries;
#[path = "schemas/op_list_schemas.rs"]
mod op_list_schemas;
#[path = "schemas/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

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
    matches!(operation, "ListDiscoverers" | "list_discoverers" | "ListRegistries" | "list_registries" | "ListSchemas" | "list_schemas" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListDiscoverers" | "list_discoverers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_discoverers::invoke(context, input)); future.await }
        "ListRegistries" | "list_registries" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_registries::invoke(context, input)); future.await }
        "ListSchemas" | "list_schemas" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_schemas::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "schemas"))),
    }
}
