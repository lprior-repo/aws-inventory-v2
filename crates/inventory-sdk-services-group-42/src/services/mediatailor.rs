use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "mediatailor/op_list_channels.rs"]
mod op_list_channels;
#[path = "mediatailor/op_list_source_locations.rs"]
mod op_list_source_locations;

fn client(context: &Context) -> Result<aws_sdk_mediatailor::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_mediatailor::Client>("aws_sdk_mediatailor", context.max_body_bytes(), || {
        let config = aws_sdk_mediatailor::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_mediatailor::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListChannels" | "list_channels" | "ListSourceLocations" | "list_source_locations")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListChannels" | "list_channels" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_channels::invoke(context, input)); future.await }
        "ListSourceLocations" | "list_source_locations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_source_locations::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "mediatailor"))),
    }
}
