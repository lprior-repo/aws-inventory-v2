use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "guardduty/op_list_custom_detection_rule_associations.rs"]
mod op_list_custom_detection_rule_associations;
#[path = "guardduty/op_list_custom_detection_rules.rs"]
mod op_list_custom_detection_rules;
#[path = "guardduty/op_list_detectors.rs"]
mod op_list_detectors;
#[path = "guardduty/op_list_filters.rs"]
mod op_list_filters;
#[path = "guardduty/op_list_malware_protection_plans.rs"]
mod op_list_malware_protection_plans;
#[path = "guardduty/op_list_publishing_destinations.rs"]
mod op_list_publishing_destinations;

fn client(context: &Context) -> Result<aws_sdk_guardduty::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_guardduty::Client>("aws_sdk_guardduty", context.max_body_bytes(), || {
        let config = aws_sdk_guardduty::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_guardduty::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListCustomDetectionRuleAssociations" | "list_custom_detection_rule_associations" | "ListCustomDetectionRules" | "list_custom_detection_rules" | "ListDetectors" | "list_detectors" | "ListFilters" | "list_filters" | "ListMalwareProtectionPlans" | "list_malware_protection_plans" | "ListPublishingDestinations" | "list_publishing_destinations")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListCustomDetectionRuleAssociations" | "list_custom_detection_rule_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_custom_detection_rule_associations::invoke(context, input)); future.await }
        "ListCustomDetectionRules" | "list_custom_detection_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_custom_detection_rules::invoke(context, input)); future.await }
        "ListDetectors" | "list_detectors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_detectors::invoke(context, input)); future.await }
        "ListFilters" | "list_filters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_filters::invoke(context, input)); future.await }
        "ListMalwareProtectionPlans" | "list_malware_protection_plans" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_malware_protection_plans::invoke(context, input)); future.await }
        "ListPublishingDestinations" | "list_publishing_destinations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_publishing_destinations::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "guardduty"))),
    }
}
