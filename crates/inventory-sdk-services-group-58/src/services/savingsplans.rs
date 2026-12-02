use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "savingsplans/op_describe_savings_plans.rs"]
mod op_describe_savings_plans;
#[path = "savingsplans/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

fn client(context: &Context) -> Result<aws_sdk_savingsplans::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_savingsplans::Client>("aws_sdk_savingsplans", context.max_body_bytes(), || {
        let config = aws_sdk_savingsplans::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_savingsplans::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeSavingsPlans" | "describe_savings_plans" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeSavingsPlans" | "describe_savings_plans" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_savings_plans::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "savingsplans"))),
    }
}
