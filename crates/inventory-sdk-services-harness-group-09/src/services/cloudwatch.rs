use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_put_alarm_mute_rule;
mod op_put_anomaly_detector;
mod op_put_composite_alarm;
mod op_put_dashboard;
mod op_put_insight_rule;
mod op_put_metric_alarm;
mod op_put_metric_stream;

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
    matches!(operation, "PutAlarmMuteRule" | "put_alarm_mute_rule" | "PutAnomalyDetector" | "put_anomaly_detector" | "PutCompositeAlarm" | "put_composite_alarm" | "PutDashboard" | "put_dashboard" | "PutInsightRule" | "put_insight_rule" | "PutMetricAlarm" | "put_metric_alarm" | "PutMetricStream" | "put_metric_stream")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "PutAlarmMuteRule" | "put_alarm_mute_rule" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_put_alarm_mute_rule::invoke(context, input)); future.await }
        "PutAnomalyDetector" | "put_anomaly_detector" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_put_anomaly_detector::invoke(context, input)); future.await }
        "PutCompositeAlarm" | "put_composite_alarm" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_put_composite_alarm::invoke(context, input)); future.await }
        "PutDashboard" | "put_dashboard" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_put_dashboard::invoke(context, input)); future.await }
        "PutInsightRule" | "put_insight_rule" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_put_insight_rule::invoke(context, input)); future.await }
        "PutMetricAlarm" | "put_metric_alarm" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_put_metric_alarm::invoke(context, input)); future.await }
        "PutMetricStream" | "put_metric_stream" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_put_metric_stream::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cloudwatch"))),
    }
}
