use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "ses/op_list_configuration_sets.rs"]
mod op_list_configuration_sets;
#[path = "ses/op_list_custom_verification_email_templates.rs"]
mod op_list_custom_verification_email_templates;
#[path = "ses/op_list_identities.rs"]
mod op_list_identities;
#[path = "ses/op_list_receipt_filters.rs"]
mod op_list_receipt_filters;
#[path = "ses/op_list_receipt_rule_sets.rs"]
mod op_list_receipt_rule_sets;
#[path = "ses/op_list_templates.rs"]
mod op_list_templates;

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
    matches!(operation, "ListConfigurationSets" | "list_configuration_sets" | "ListCustomVerificationEmailTemplates" | "list_custom_verification_email_templates" | "ListIdentities" | "list_identities" | "ListReceiptFilters" | "list_receipt_filters" | "ListReceiptRuleSets" | "list_receipt_rule_sets" | "ListTemplates" | "list_templates")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListConfigurationSets" | "list_configuration_sets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_configuration_sets::invoke(context, input)); future.await }
        "ListCustomVerificationEmailTemplates" | "list_custom_verification_email_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_custom_verification_email_templates::invoke(context, input)); future.await }
        "ListIdentities" | "list_identities" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_identities::invoke(context, input)); future.await }
        "ListReceiptFilters" | "list_receipt_filters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_receipt_filters::invoke(context, input)); future.await }
        "ListReceiptRuleSets" | "list_receipt_rule_sets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_receipt_rule_sets::invoke(context, input)); future.await }
        "ListTemplates" | "list_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_templates::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ses"))),
    }
}
