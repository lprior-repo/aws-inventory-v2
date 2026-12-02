use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "cloudtrail/op_describe_trails.rs"]
mod op_describe_trails;
#[path = "cloudtrail/op_get_channel.rs"]
mod op_get_channel;
#[path = "cloudtrail/op_get_event_data_store.rs"]
mod op_get_event_data_store;
#[path = "cloudtrail/op_get_trail.rs"]
mod op_get_trail;
#[path = "cloudtrail/op_list_channels.rs"]
mod op_list_channels;
#[path = "cloudtrail/op_list_dashboards.rs"]
mod op_list_dashboards;
#[path = "cloudtrail/op_list_event_data_stores.rs"]
mod op_list_event_data_stores;
#[path = "cloudtrail/op_list_imports.rs"]
mod op_list_imports;

fn client(context: &Context) -> Result<aws_sdk_cloudtrail::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_cloudtrail::Client>("aws_sdk_cloudtrail", context.max_body_bytes(), || {
        let config = aws_sdk_cloudtrail::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_cloudtrail::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeTrails" | "describe_trails" | "GetChannel" | "get_channel" | "GetEventDataStore" | "get_event_data_store" | "GetTrail" | "get_trail" | "ListChannels" | "list_channels" | "ListDashboards" | "list_dashboards" | "ListEventDataStores" | "list_event_data_stores" | "ListImports" | "list_imports")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeTrails" | "describe_trails" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_trails::invoke(context, input)); future.await }
        "GetChannel" | "get_channel" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_channel::invoke(context, input)); future.await }
        "GetEventDataStore" | "get_event_data_store" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_event_data_store::invoke(context, input)); future.await }
        "GetTrail" | "get_trail" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_trail::invoke(context, input)); future.await }
        "ListChannels" | "list_channels" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_channels::invoke(context, input)); future.await }
        "ListDashboards" | "list_dashboards" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_dashboards::invoke(context, input)); future.await }
        "ListEventDataStores" | "list_event_data_stores" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_event_data_stores::invoke(context, input)); future.await }
        "ListImports" | "list_imports" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_imports::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cloudtrail"))),
    }
}
