use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "mediastore/op_describe_container.rs"]
mod op_describe_container;
#[path = "mediastore/op_list_containers.rs"]
mod op_list_containers;

fn client(context: &Context) -> Result<aws_sdk_mediastore::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_mediastore::Client>("aws_sdk_mediastore", context.max_body_bytes(), || {
        let config = aws_sdk_mediastore::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_mediastore::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeContainer" | "describe_container" | "ListContainers" | "list_containers")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeContainer" | "describe_container" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_container::invoke(context, input)); future.await }
        "ListContainers" | "list_containers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_containers::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "mediastore"))),
    }
}
