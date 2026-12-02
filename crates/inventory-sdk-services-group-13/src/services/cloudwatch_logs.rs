use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "cloudwatch_logs/op_describe_deliveries.rs"]
mod op_describe_deliveries;
#[path = "cloudwatch_logs/op_describe_delivery_destinations.rs"]
mod op_describe_delivery_destinations;
#[path = "cloudwatch_logs/op_describe_delivery_sources.rs"]
mod op_describe_delivery_sources;
#[path = "cloudwatch_logs/op_describe_destinations.rs"]
mod op_describe_destinations;
#[path = "cloudwatch_logs/op_describe_export_tasks.rs"]
mod op_describe_export_tasks;
#[path = "cloudwatch_logs/op_describe_import_tasks.rs"]
mod op_describe_import_tasks;
#[path = "cloudwatch_logs/op_describe_log_groups.rs"]
mod op_describe_log_groups;
#[path = "cloudwatch_logs/op_describe_log_streams.rs"]
mod op_describe_log_streams;
#[path = "cloudwatch_logs/op_describe_lookup_tables.rs"]
mod op_describe_lookup_tables;
#[path = "cloudwatch_logs/op_describe_metric_filters.rs"]
mod op_describe_metric_filters;
#[path = "cloudwatch_logs/op_describe_resource_policies.rs"]
mod op_describe_resource_policies;
#[path = "cloudwatch_logs/op_describe_subscription_filters.rs"]
mod op_describe_subscription_filters;
#[path = "cloudwatch_logs/op_list_integrations.rs"]
mod op_list_integrations;
#[path = "cloudwatch_logs/op_list_log_anomaly_detectors.rs"]
mod op_list_log_anomaly_detectors;
#[path = "cloudwatch_logs/op_list_log_groups.rs"]
mod op_list_log_groups;
#[path = "cloudwatch_logs/op_list_scheduled_queries.rs"]
mod op_list_scheduled_queries;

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
    matches!(operation, "DescribeDeliveries" | "describe_deliveries" | "DescribeDeliveryDestinations" | "describe_delivery_destinations" | "DescribeDeliverySources" | "describe_delivery_sources" | "DescribeDestinations" | "describe_destinations" | "DescribeExportTasks" | "describe_export_tasks" | "DescribeImportTasks" | "describe_import_tasks" | "DescribeLogGroups" | "describe_log_groups" | "DescribeLogStreams" | "describe_log_streams" | "DescribeLookupTables" | "describe_lookup_tables" | "DescribeMetricFilters" | "describe_metric_filters" | "DescribeResourcePolicies" | "describe_resource_policies" | "DescribeSubscriptionFilters" | "describe_subscription_filters" | "ListIntegrations" | "list_integrations" | "ListLogAnomalyDetectors" | "list_log_anomaly_detectors" | "ListLogGroups" | "list_log_groups" | "ListScheduledQueries" | "list_scheduled_queries")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeDeliveries" | "describe_deliveries" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_deliveries::invoke(context, input)); future.await }
        "DescribeDeliveryDestinations" | "describe_delivery_destinations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_delivery_destinations::invoke(context, input)); future.await }
        "DescribeDeliverySources" | "describe_delivery_sources" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_delivery_sources::invoke(context, input)); future.await }
        "DescribeDestinations" | "describe_destinations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_destinations::invoke(context, input)); future.await }
        "DescribeExportTasks" | "describe_export_tasks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_export_tasks::invoke(context, input)); future.await }
        "DescribeImportTasks" | "describe_import_tasks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_import_tasks::invoke(context, input)); future.await }
        "DescribeLogGroups" | "describe_log_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_log_groups::invoke(context, input)); future.await }
        "DescribeLogStreams" | "describe_log_streams" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_log_streams::invoke(context, input)); future.await }
        "DescribeLookupTables" | "describe_lookup_tables" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_lookup_tables::invoke(context, input)); future.await }
        "DescribeMetricFilters" | "describe_metric_filters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_metric_filters::invoke(context, input)); future.await }
        "DescribeResourcePolicies" | "describe_resource_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_resource_policies::invoke(context, input)); future.await }
        "DescribeSubscriptionFilters" | "describe_subscription_filters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_subscription_filters::invoke(context, input)); future.await }
        "ListIntegrations" | "list_integrations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_integrations::invoke(context, input)); future.await }
        "ListLogAnomalyDetectors" | "list_log_anomaly_detectors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_log_anomaly_detectors::invoke(context, input)); future.await }
        "ListLogGroups" | "list_log_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_log_groups::invoke(context, input)); future.await }
        "ListScheduledQueries" | "list_scheduled_queries" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_scheduled_queries::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cloudwatch-logs"))),
    }
}
