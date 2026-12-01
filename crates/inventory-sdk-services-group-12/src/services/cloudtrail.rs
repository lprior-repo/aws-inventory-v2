use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "DescribeTrails" | "describe_trails" => true,
        "GetChannel" | "get_channel" => true,
        "GetEventDataStore" | "get_event_data_store" => true,
        "GetTrail" | "get_trail" => true,
        "ListChannels" | "list_channels" => true,
        "ListDashboards" | "list_dashboards" => true,
        "ListEventDataStores" | "list_event_data_stores" => true,
        "ListImports" | "list_imports" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeTrails" | "describe_trails" => op_describe_trails::invoke(context, input).await,
        "GetChannel" | "get_channel" => op_get_channel::invoke(context, input).await,
        "GetEventDataStore" | "get_event_data_store" => op_get_event_data_store::invoke(context, input).await,
        "GetTrail" | "get_trail" => op_get_trail::invoke(context, input).await,
        "ListChannels" | "list_channels" => op_list_channels::invoke(context, input).await,
        "ListDashboards" | "list_dashboards" => op_list_dashboards::invoke(context, input).await,
        "ListEventDataStores" | "list_event_data_stores" => op_list_event_data_stores::invoke(context, input).await,
        "ListImports" | "list_imports" => op_list_imports::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cloudtrail"))),
    }
}
