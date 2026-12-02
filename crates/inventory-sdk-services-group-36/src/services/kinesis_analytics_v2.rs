use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "kinesis_analytics_v2/op_list_applications.rs"]
mod op_list_applications;
#[path = "kinesis_analytics_v2/op_list_snapshots.rs"]
mod op_list_snapshots;

fn client(context: &Context) -> Result<aws_sdk_kinesisanalyticsv2::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_kinesisanalyticsv2::Client>("aws_sdk_kinesisanalyticsv2", context.max_body_bytes(), || {
        let config = aws_sdk_kinesisanalyticsv2::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_kinesisanalyticsv2::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListApplications" | "list_applications" | "ListSnapshots" | "list_snapshots")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListApplications" | "list_applications" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_applications::invoke(context, input)); future.await }
        "ListSnapshots" | "list_snapshots" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_snapshots::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "kinesis-analytics-v2"))),
    }
}
