use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "appmonetization/op_list_apps.rs"]
mod op_list_apps;
#[path = "appmonetization/op_list_one_time_prices.rs"]
mod op_list_one_time_prices;
#[path = "appmonetization/op_list_plans.rs"]
mod op_list_plans;

fn client(context: &Context) -> Result<aws_sdk_appmonetization::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_appmonetization::Client>("aws_sdk_appmonetization", context.max_body_bytes(), || {
        let config = aws_sdk_appmonetization::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_appmonetization::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListApps" | "list_apps" => true,
        "ListOneTimePrices" | "list_one_time_prices" => true,
        "ListPlans" | "list_plans" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListApps" | "list_apps" => op_list_apps::invoke(context, input).await,
        "ListOneTimePrices" | "list_one_time_prices" => op_list_one_time_prices::invoke(context, input).await,
        "ListPlans" | "list_plans" => op_list_plans::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "appmonetization"))),
    }
}
