use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "pricing_plan_manager/op_list_subscriptions.rs"]
mod op_list_subscriptions;

fn client(context: &Context) -> Result<aws_sdk_pricingplanmanager::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_pricingplanmanager::Client>("aws_sdk_pricingplanmanager", context.max_body_bytes(), || {
        let config = aws_sdk_pricingplanmanager::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_pricingplanmanager::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListSubscriptions" | "list_subscriptions")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListSubscriptions" | "list_subscriptions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_subscriptions::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "pricing-plan-manager"))),
    }
}
