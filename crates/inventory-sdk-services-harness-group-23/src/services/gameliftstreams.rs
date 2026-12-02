use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "gameliftstreams/op_create_application.rs"]
mod op_create_application;
#[path = "gameliftstreams/op_create_stream_group.rs"]
mod op_create_stream_group;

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
    matches!(operation, "CreateApplication" | "create_application" | "CreateStreamGroup" | "create_stream_group")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateApplication" | "create_application" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_application::invoke(context, input)); future.await }
        "CreateStreamGroup" | "create_stream_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_stream_group::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "gameliftstreams"))),
    }
}
