use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "ListConfigurationSets" | "list_configuration_sets" => true,
        "ListCustomVerificationEmailTemplates" | "list_custom_verification_email_templates" => true,
        "ListIdentities" | "list_identities" => true,
        "ListReceiptFilters" | "list_receipt_filters" => true,
        "ListReceiptRuleSets" | "list_receipt_rule_sets" => true,
        "ListTemplates" | "list_templates" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListConfigurationSets" | "list_configuration_sets" => op_list_configuration_sets::invoke(context, input).await,
        "ListCustomVerificationEmailTemplates" | "list_custom_verification_email_templates" => op_list_custom_verification_email_templates::invoke(context, input).await,
        "ListIdentities" | "list_identities" => op_list_identities::invoke(context, input).await,
        "ListReceiptFilters" | "list_receipt_filters" => op_list_receipt_filters::invoke(context, input).await,
        "ListReceiptRuleSets" | "list_receipt_rule_sets" => op_list_receipt_rule_sets::invoke(context, input).await,
        "ListTemplates" | "list_templates" => op_list_templates::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ses"))),
    }
}
