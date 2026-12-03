use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_describe_directories;
mod op_describe_event_topics;
mod op_describe_snapshots;
mod op_describe_trusts;
mod op_list_ad_assessments;
mod op_list_log_subscriptions;

fn client(context: &Context) -> Result<aws_sdk_directory::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_directory::Client>("aws_sdk_directory", context.max_body_bytes(), || {
        let config = aws_sdk_directory::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_directory::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeDirectories" | "describe_directories" | "DescribeEventTopics" | "describe_event_topics" | "DescribeSnapshots" | "describe_snapshots" | "DescribeTrusts" | "describe_trusts" | "ListADAssessments" | "list_ad_assessments" | "ListLogSubscriptions" | "list_log_subscriptions")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeDirectories" | "describe_directories" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_directories::invoke(context, input)); future.await }
        "DescribeEventTopics" | "describe_event_topics" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_event_topics::invoke(context, input)); future.await }
        "DescribeSnapshots" | "describe_snapshots" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_snapshots::invoke(context, input)); future.await }
        "DescribeTrusts" | "describe_trusts" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_trusts::invoke(context, input)); future.await }
        "ListADAssessments" | "list_ad_assessments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_ad_assessments::invoke(context, input)); future.await }
        "ListLogSubscriptions" | "list_log_subscriptions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_log_subscriptions::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "directory-service"))),
    }
}
