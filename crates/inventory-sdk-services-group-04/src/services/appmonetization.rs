use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "ListApps" | "list_apps" | "ListOneTimePrices" | "list_one_time_prices" | "ListPlans" | "list_plans")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListApps" | "list_apps" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_apps::invoke(context, input)); future.await }
        "ListOneTimePrices" | "list_one_time_prices" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_one_time_prices::invoke(context, input)); future.await }
        "ListPlans" | "list_plans" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_plans::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "appmonetization"))),
    }
}
