use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "ses/op_create_configuration_set.rs"]
mod op_create_configuration_set;
#[path = "ses/op_create_receipt_filter.rs"]
mod op_create_receipt_filter;
#[path = "ses/op_create_receipt_rule_set.rs"]
mod op_create_receipt_rule_set;
#[path = "ses/op_create_template.rs"]
mod op_create_template;

fn client(context: &Context) -> Result<aws_sdk_ses::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_ses::Client>("aws_sdk_ses", context.max_body_bytes(), || {
        let config = aws_sdk_ses::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_ses::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateConfigurationSet" | "create_configuration_set" | "CreateReceiptFilter" | "create_receipt_filter" | "CreateReceiptRuleSet" | "create_receipt_rule_set" | "CreateTemplate" | "create_template")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateConfigurationSet" | "create_configuration_set" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_configuration_set::invoke(context, input)); future.await }
        "CreateReceiptFilter" | "create_receipt_filter" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_receipt_filter::invoke(context, input)); future.await }
        "CreateReceiptRuleSet" | "create_receipt_rule_set" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_receipt_rule_set::invoke(context, input)); future.await }
        "CreateTemplate" | "create_template" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_template::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ses"))),
    }
}
