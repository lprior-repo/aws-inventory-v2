use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "repostspace/op_list_spaces.rs"]
mod op_list_spaces;
#[path = "repostspace/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

fn client(context: &Context) -> Result<aws_sdk_repostspace::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_repostspace::Client>("aws_sdk_repostspace", context.max_body_bytes(), || {
        let config = aws_sdk_repostspace::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_repostspace::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListSpaces" | "list_spaces" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListSpaces" | "list_spaces" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_spaces::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "repostspace"))),
    }
}
