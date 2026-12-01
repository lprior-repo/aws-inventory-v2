use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "amp/op_create_anomaly_detector.rs"]
mod op_create_anomaly_detector;
#[path = "amp/op_create_scraper.rs"]
mod op_create_scraper;
#[path = "amp/op_create_workspace.rs"]
mod op_create_workspace;

fn client(context: &Context) -> Result<aws_sdk_amp::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_amp::Client>("aws_sdk_amp", context.max_body_bytes(), || {
        let config = aws_sdk_amp::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_amp::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateAnomalyDetector" | "create_anomaly_detector" => true,
        "CreateScraper" | "create_scraper" => true,
        "CreateWorkspace" | "create_workspace" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAnomalyDetector" | "create_anomaly_detector" => op_create_anomaly_detector::invoke(context, input).await,
        "CreateScraper" | "create_scraper" => op_create_scraper::invoke(context, input).await,
        "CreateWorkspace" | "create_workspace" => op_create_workspace::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "amp"))),
    }
}
