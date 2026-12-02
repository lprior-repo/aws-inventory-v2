use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "servicediscovery/op_list_operations.rs"]
mod op_list_operations;
#[path = "servicediscovery/op_list_services.rs"]
mod op_list_services;
#[path = "servicediscovery/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

fn client(context: &Context) -> Result<aws_sdk_servicediscovery::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_servicediscovery::Client>("aws_sdk_servicediscovery", context.max_body_bytes(), || {
        let config = aws_sdk_servicediscovery::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_servicediscovery::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListOperations" | "list_operations" | "ListServices" | "list_services" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListOperations" | "list_operations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_operations::invoke(context, input)); future.await }
        "ListServices" | "list_services" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_services::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "servicediscovery"))),
    }
}
