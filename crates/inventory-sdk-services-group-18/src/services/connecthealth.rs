use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "connecthealth/op_list_datasets.rs"]
mod op_list_datasets;
#[path = "connecthealth/op_list_domains.rs"]
mod op_list_domains;
#[path = "connecthealth/op_list_subscriptions.rs"]
mod op_list_subscriptions;

fn client(context: &Context) -> Result<aws_sdk_connecthealth::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_connecthealth::Client>("aws_sdk_connecthealth", context.max_body_bytes(), || {
        let config = aws_sdk_connecthealth::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_connecthealth::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListDatasets" | "list_datasets" => true,
        "ListDomains" | "list_domains" => true,
        "ListSubscriptions" | "list_subscriptions" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListDatasets" | "list_datasets" => op_list_datasets::invoke(context, input).await,
        "ListDomains" | "list_domains" => op_list_domains::invoke(context, input).await,
        "ListSubscriptions" | "list_subscriptions" => op_list_subscriptions::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "connecthealth"))),
    }
}
