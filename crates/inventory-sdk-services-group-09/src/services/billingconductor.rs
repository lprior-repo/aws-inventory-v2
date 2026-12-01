use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "billingconductor/op_list_billing_groups.rs"]
mod op_list_billing_groups;
#[path = "billingconductor/op_list_custom_line_items.rs"]
mod op_list_custom_line_items;
#[path = "billingconductor/op_list_pricing_plans.rs"]
mod op_list_pricing_plans;
#[path = "billingconductor/op_list_pricing_rules.rs"]
mod op_list_pricing_rules;

fn client(context: &Context) -> Result<aws_sdk_billingconductor::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_billingconductor::Client>("aws_sdk_billingconductor", context.max_body_bytes(), || {
        let config = aws_sdk_billingconductor::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_billingconductor::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListBillingGroups" | "list_billing_groups" => true,
        "ListCustomLineItems" | "list_custom_line_items" => true,
        "ListPricingPlans" | "list_pricing_plans" => true,
        "ListPricingRules" | "list_pricing_rules" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListBillingGroups" | "list_billing_groups" => op_list_billing_groups::invoke(context, input).await,
        "ListCustomLineItems" | "list_custom_line_items" => op_list_custom_line_items::invoke(context, input).await,
        "ListPricingPlans" | "list_pricing_plans" => op_list_pricing_plans::invoke(context, input).await,
        "ListPricingRules" | "list_pricing_rules" => op_list_pricing_rules::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "billingconductor"))),
    }
}
