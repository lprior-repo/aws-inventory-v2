use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "directory_service/op_describe_directories.rs"]
mod op_describe_directories;
#[path = "directory_service/op_describe_event_topics.rs"]
mod op_describe_event_topics;
#[path = "directory_service/op_describe_snapshots.rs"]
mod op_describe_snapshots;
#[path = "directory_service/op_describe_trusts.rs"]
mod op_describe_trusts;
#[path = "directory_service/op_list_ad_assessments.rs"]
mod op_list_ad_assessments;
#[path = "directory_service/op_list_log_subscriptions.rs"]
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
    match operation {
        "DescribeDirectories" | "describe_directories" => true,
        "DescribeEventTopics" | "describe_event_topics" => true,
        "DescribeSnapshots" | "describe_snapshots" => true,
        "DescribeTrusts" | "describe_trusts" => true,
        "ListADAssessments" | "list_ad_assessments" => true,
        "ListLogSubscriptions" | "list_log_subscriptions" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeDirectories" | "describe_directories" => op_describe_directories::invoke(context, input).await,
        "DescribeEventTopics" | "describe_event_topics" => op_describe_event_topics::invoke(context, input).await,
        "DescribeSnapshots" | "describe_snapshots" => op_describe_snapshots::invoke(context, input).await,
        "DescribeTrusts" | "describe_trusts" => op_describe_trusts::invoke(context, input).await,
        "ListADAssessments" | "list_ad_assessments" => op_list_ad_assessments::invoke(context, input).await,
        "ListLogSubscriptions" | "list_log_subscriptions" => op_list_log_subscriptions::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "directory-service"))),
    }
}
