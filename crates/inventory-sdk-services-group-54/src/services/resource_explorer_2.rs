use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "resource_explorer_2/op_get_index.rs"]
mod op_get_index;
#[path = "resource_explorer_2/op_list_streaming_access_for_services.rs"]
mod op_list_streaming_access_for_services;
#[path = "resource_explorer_2/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;
#[path = "resource_explorer_2/op_list_views.rs"]
mod op_list_views;

fn client(context: &Context) -> Result<aws_sdk_resourceexplorer2::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_resourceexplorer2::Client>("aws_sdk_resourceexplorer2", context.max_body_bytes(), || {
        let config = aws_sdk_resourceexplorer2::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_resourceexplorer2::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetIndex" | "get_index" | "ListStreamingAccessForServices" | "list_streaming_access_for_services" | "ListTagsForResource" | "list_tags_for_resource" | "ListViews" | "list_views")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetIndex" | "get_index" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_index::invoke(context, input)); future.await }
        "ListStreamingAccessForServices" | "list_streaming_access_for_services" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_streaming_access_for_services::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        "ListViews" | "list_views" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_views::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "resource-explorer-2"))),
    }
}
