use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "guardduty/op_create_detector.rs"]
mod op_create_detector;
#[path = "guardduty/op_create_filter.rs"]
mod op_create_filter;
#[path = "guardduty/op_create_malware_protection_plan.rs"]
mod op_create_malware_protection_plan;
#[path = "guardduty/op_create_publishing_destination.rs"]
mod op_create_publishing_destination;

fn client(context: &Context) -> Result<aws_sdk_guardduty::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_guardduty::Client>("aws_sdk_guardduty", context.max_body_bytes(), || {
        let config = aws_sdk_guardduty::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_guardduty::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateDetector" | "create_detector" => true,
        "CreateFilter" | "create_filter" => true,
        "CreateMalwareProtectionPlan" | "create_malware_protection_plan" => true,
        "CreatePublishingDestination" | "create_publishing_destination" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateDetector" | "create_detector" => op_create_detector::invoke(context, input).await,
        "CreateFilter" | "create_filter" => op_create_filter::invoke(context, input).await,
        "CreateMalwareProtectionPlan" | "create_malware_protection_plan" => op_create_malware_protection_plan::invoke(context, input).await,
        "CreatePublishingDestination" | "create_publishing_destination" => op_create_publishing_destination::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "guardduty"))),
    }
}
