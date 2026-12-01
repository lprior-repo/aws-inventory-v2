use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "DescribeDeliveries" | "describe_deliveries" => true,
        "DescribeDeliveryDestinations" | "describe_delivery_destinations" => true,
        "DescribeDeliverySources" | "describe_delivery_sources" => true,
        "DescribeDestinations" | "describe_destinations" => true,
        "DescribeExportTasks" | "describe_export_tasks" => true,
        "DescribeImportTasks" | "describe_import_tasks" => true,
        "DescribeLogGroups" | "describe_log_groups" => true,
        "DescribeLogStreams" | "describe_log_streams" => true,
        "DescribeLookupTables" | "describe_lookup_tables" => true,
        "DescribeMetricFilters" | "describe_metric_filters" => true,
        "DescribeResourcePolicies" | "describe_resource_policies" => true,
        "DescribeSubscriptionFilters" | "describe_subscription_filters" => true,
        "ListIntegrations" | "list_integrations" => true,
        "ListLogAnomalyDetectors" | "list_log_anomaly_detectors" => true,
        "ListLogGroups" | "list_log_groups" => true,
        "ListScheduledQueries" | "list_scheduled_queries" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeDeliveries" | "describe_deliveries" => op_describe_deliveries::invoke(context, input).await,
        "DescribeDeliveryDestinations" | "describe_delivery_destinations" => op_describe_delivery_destinations::invoke(context, input).await,
        "DescribeDeliverySources" | "describe_delivery_sources" => op_describe_delivery_sources::invoke(context, input).await,
        "DescribeDestinations" | "describe_destinations" => op_describe_destinations::invoke(context, input).await,
        "DescribeExportTasks" | "describe_export_tasks" => op_describe_export_tasks::invoke(context, input).await,
        "DescribeImportTasks" | "describe_import_tasks" => op_describe_import_tasks::invoke(context, input).await,
        "DescribeLogGroups" | "describe_log_groups" => op_describe_log_groups::invoke(context, input).await,
        "DescribeLogStreams" | "describe_log_streams" => op_describe_log_streams::invoke(context, input).await,
        "DescribeLookupTables" | "describe_lookup_tables" => op_describe_lookup_tables::invoke(context, input).await,
        "DescribeMetricFilters" | "describe_metric_filters" => op_describe_metric_filters::invoke(context, input).await,
        "DescribeResourcePolicies" | "describe_resource_policies" => op_describe_resource_policies::invoke(context, input).await,
        "DescribeSubscriptionFilters" | "describe_subscription_filters" => op_describe_subscription_filters::invoke(context, input).await,
        "ListIntegrations" | "list_integrations" => op_list_integrations::invoke(context, input).await,
        "ListLogAnomalyDetectors" | "list_log_anomaly_detectors" => op_list_log_anomaly_detectors::invoke(context, input).await,
        "ListLogGroups" | "list_log_groups" => op_list_log_groups::invoke(context, input).await,
        "ListScheduledQueries" | "list_scheduled_queries" => op_list_scheduled_queries::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cloudwatch-logs"))),
    }
}
