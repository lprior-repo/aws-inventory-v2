use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "cloudwatch/op_describe_alarms.rs"]
mod op_describe_alarms;
#[path = "cloudwatch/op_describe_anomaly_detectors.rs"]
mod op_describe_anomaly_detectors;
#[path = "cloudwatch/op_describe_insight_rules.rs"]
mod op_describe_insight_rules;
#[path = "cloudwatch/op_get_dashboard.rs"]
mod op_get_dashboard;
#[path = "cloudwatch/op_get_dataset.rs"]
mod op_get_dataset;
#[path = "cloudwatch/op_get_metric_stream.rs"]
mod op_get_metric_stream;
#[path = "cloudwatch/op_get_o_tel_enrichment.rs"]
mod op_get_o_tel_enrichment;
#[path = "cloudwatch/op_list_alarm_mute_rules.rs"]
mod op_list_alarm_mute_rules;
#[path = "cloudwatch/op_list_dashboards.rs"]
mod op_list_dashboards;
#[path = "cloudwatch/op_list_metric_data_query_definitions.rs"]
mod op_list_metric_data_query_definitions;
#[path = "cloudwatch/op_list_metric_streams.rs"]
mod op_list_metric_streams;

fn client(context: &Context) -> Result<aws_sdk_cloudwatch::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_cloudwatch::Client>("aws_sdk_cloudwatch", context.max_body_bytes(), || {
        let config = aws_sdk_cloudwatch::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_cloudwatch::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeAlarms" | "describe_alarms" | "DescribeAnomalyDetectors" | "describe_anomaly_detectors" | "DescribeInsightRules" | "describe_insight_rules" | "GetDashboard" | "get_dashboard" | "GetDataset" | "get_dataset" | "GetMetricStream" | "get_metric_stream" | "GetOTelEnrichment" | "get_o_tel_enrichment" | "ListAlarmMuteRules" | "list_alarm_mute_rules" | "ListDashboards" | "list_dashboards" | "ListMetricDataQueryDefinitions" | "list_metric_data_query_definitions" | "ListMetricStreams" | "list_metric_streams")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeAlarms" | "describe_alarms" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_alarms::invoke(context, input)); future.await }
        "DescribeAnomalyDetectors" | "describe_anomaly_detectors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_anomaly_detectors::invoke(context, input)); future.await }
        "DescribeInsightRules" | "describe_insight_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_insight_rules::invoke(context, input)); future.await }
        "GetDashboard" | "get_dashboard" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_dashboard::invoke(context, input)); future.await }
        "GetDataset" | "get_dataset" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_dataset::invoke(context, input)); future.await }
        "GetMetricStream" | "get_metric_stream" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_metric_stream::invoke(context, input)); future.await }
        "GetOTelEnrichment" | "get_o_tel_enrichment" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_o_tel_enrichment::invoke(context, input)); future.await }
        "ListAlarmMuteRules" | "list_alarm_mute_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_alarm_mute_rules::invoke(context, input)); future.await }
        "ListDashboards" | "list_dashboards" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_dashboards::invoke(context, input)); future.await }
        "ListMetricDataQueryDefinitions" | "list_metric_data_query_definitions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_metric_data_query_definitions::invoke(context, input)); future.await }
        "ListMetricStreams" | "list_metric_streams" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_metric_streams::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cloudwatch"))),
    }
}
