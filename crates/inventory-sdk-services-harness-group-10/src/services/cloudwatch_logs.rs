use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "cloudwatch_logs/op_create_delivery.rs"]
mod op_create_delivery;
#[path = "cloudwatch_logs/op_create_export_task.rs"]
mod op_create_export_task;
#[path = "cloudwatch_logs/op_create_import_task.rs"]
mod op_create_import_task;
#[path = "cloudwatch_logs/op_create_log_anomaly_detector.rs"]
mod op_create_log_anomaly_detector;
#[path = "cloudwatch_logs/op_create_log_group.rs"]
mod op_create_log_group;
#[path = "cloudwatch_logs/op_create_log_stream.rs"]
mod op_create_log_stream;
#[path = "cloudwatch_logs/op_create_lookup_table.rs"]
mod op_create_lookup_table;
#[path = "cloudwatch_logs/op_create_scheduled_query.rs"]
mod op_create_scheduled_query;
#[path = "cloudwatch_logs/op_put_delivery_destination.rs"]
mod op_put_delivery_destination;
#[path = "cloudwatch_logs/op_put_delivery_source.rs"]
mod op_put_delivery_source;
#[path = "cloudwatch_logs/op_put_destination.rs"]
mod op_put_destination;
#[path = "cloudwatch_logs/op_put_integration.rs"]
mod op_put_integration;
#[path = "cloudwatch_logs/op_put_metric_filter.rs"]
mod op_put_metric_filter;
#[path = "cloudwatch_logs/op_put_resource_policy.rs"]
mod op_put_resource_policy;

fn client(context: &Context) -> Result<aws_sdk_cloudwatchlogs::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_cloudwatchlogs::Client>("aws_sdk_cloudwatchlogs", context.max_body_bytes(), || {
        let config = aws_sdk_cloudwatchlogs::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_cloudwatchlogs::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateDelivery" | "create_delivery" | "CreateExportTask" | "create_export_task" | "CreateImportTask" | "create_import_task" | "CreateLogAnomalyDetector" | "create_log_anomaly_detector" | "CreateLogGroup" | "create_log_group" | "CreateLogStream" | "create_log_stream" | "CreateLookupTable" | "create_lookup_table" | "CreateScheduledQuery" | "create_scheduled_query" | "PutDeliveryDestination" | "put_delivery_destination" | "PutDeliverySource" | "put_delivery_source" | "PutDestination" | "put_destination" | "PutIntegration" | "put_integration" | "PutMetricFilter" | "put_metric_filter" | "PutResourcePolicy" | "put_resource_policy")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateDelivery" | "create_delivery" => op_create_delivery::invoke(context, input).await,
        "CreateExportTask" | "create_export_task" => op_create_export_task::invoke(context, input).await,
        "CreateImportTask" | "create_import_task" => op_create_import_task::invoke(context, input).await,
        "CreateLogAnomalyDetector" | "create_log_anomaly_detector" => op_create_log_anomaly_detector::invoke(context, input).await,
        "CreateLogGroup" | "create_log_group" => op_create_log_group::invoke(context, input).await,
        "CreateLogStream" | "create_log_stream" => op_create_log_stream::invoke(context, input).await,
        "CreateLookupTable" | "create_lookup_table" => op_create_lookup_table::invoke(context, input).await,
        "CreateScheduledQuery" | "create_scheduled_query" => op_create_scheduled_query::invoke(context, input).await,
        "PutDeliveryDestination" | "put_delivery_destination" => op_put_delivery_destination::invoke(context, input).await,
        "PutDeliverySource" | "put_delivery_source" => op_put_delivery_source::invoke(context, input).await,
        "PutDestination" | "put_destination" => op_put_destination::invoke(context, input).await,
        "PutIntegration" | "put_integration" => op_put_integration::invoke(context, input).await,
        "PutMetricFilter" | "put_metric_filter" => op_put_metric_filter::invoke(context, input).await,
        "PutResourcePolicy" | "put_resource_policy" => op_put_resource_policy::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cloudwatch-logs"))),
    }
}
