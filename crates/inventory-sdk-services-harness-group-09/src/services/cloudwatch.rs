use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "cloudwatch/op_put_alarm_mute_rule.rs"]
mod op_put_alarm_mute_rule;
#[path = "cloudwatch/op_put_anomaly_detector.rs"]
mod op_put_anomaly_detector;
#[path = "cloudwatch/op_put_dashboard.rs"]
mod op_put_dashboard;
#[path = "cloudwatch/op_put_insight_rule.rs"]
mod op_put_insight_rule;
#[path = "cloudwatch/op_put_metric_alarm.rs"]
mod op_put_metric_alarm;
#[path = "cloudwatch/op_put_metric_stream.rs"]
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
    match operation {
        "PutAlarmMuteRule" | "put_alarm_mute_rule" => true,
        "PutAnomalyDetector" | "put_anomaly_detector" => true,
        "PutDashboard" | "put_dashboard" => true,
        "PutInsightRule" | "put_insight_rule" => true,
        "PutMetricAlarm" | "put_metric_alarm" => true,
        "PutMetricStream" | "put_metric_stream" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "PutAlarmMuteRule" | "put_alarm_mute_rule" => op_put_alarm_mute_rule::invoke(context, input).await,
        "PutAnomalyDetector" | "put_anomaly_detector" => op_put_anomaly_detector::invoke(context, input).await,
        "PutDashboard" | "put_dashboard" => op_put_dashboard::invoke(context, input).await,
        "PutInsightRule" | "put_insight_rule" => op_put_insight_rule::invoke(context, input).await,
        "PutMetricAlarm" | "put_metric_alarm" => op_put_metric_alarm::invoke(context, input).await,
        "PutMetricStream" | "put_metric_stream" => op_put_metric_stream::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cloudwatch"))),
    }
}
