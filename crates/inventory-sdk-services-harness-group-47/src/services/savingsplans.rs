use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "savingsplans/op_create_savings_plan.rs"]
mod op_create_savings_plan;
#[path = "savingsplans/op_describe_savings_plans_offerings.rs"]
mod op_describe_savings_plans_offerings;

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
    match operation {
        "CreateSavingsPlan" | "create_savings_plan" => true,
        "DescribeSavingsPlansOfferings" | "describe_savings_plans_offerings" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateSavingsPlan" | "create_savings_plan" => op_create_savings_plan::invoke(context, input).await,
        "DescribeSavingsPlansOfferings" | "describe_savings_plans_offerings" => op_describe_savings_plans_offerings::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "savingsplans"))),
    }
}
