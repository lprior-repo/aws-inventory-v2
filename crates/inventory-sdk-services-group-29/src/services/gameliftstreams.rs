use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "gameliftstreams/op_list_applications.rs"]
mod op_list_applications;
#[path = "gameliftstreams/op_list_stream_groups.rs"]
mod op_list_stream_groups;

fn client(context: &Context) -> Result<aws_sdk_gameliftstreams::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_gameliftstreams::Client>("aws_sdk_gameliftstreams", context.max_body_bytes(), || {
        let config = aws_sdk_gameliftstreams::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_gameliftstreams::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListApplications" | "list_applications" | "ListStreamGroups" | "list_stream_groups")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListApplications" | "list_applications" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_applications::invoke(context, input)); future.await }
        "ListStreamGroups" | "list_stream_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_stream_groups::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "gameliftstreams"))),
    }
}
