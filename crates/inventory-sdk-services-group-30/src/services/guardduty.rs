use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "ListCustomDetectionRuleAssociations" | "list_custom_detection_rule_associations" => true,
        "ListCustomDetectionRules" | "list_custom_detection_rules" => true,
        "ListDetectors" | "list_detectors" => true,
        "ListFilters" | "list_filters" => true,
        "ListMalwareProtectionPlans" | "list_malware_protection_plans" => true,
        "ListPublishingDestinations" | "list_publishing_destinations" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListCustomDetectionRuleAssociations" | "list_custom_detection_rule_associations" => op_list_custom_detection_rule_associations::invoke(context, input).await,
        "ListCustomDetectionRules" | "list_custom_detection_rules" => op_list_custom_detection_rules::invoke(context, input).await,
        "ListDetectors" | "list_detectors" => op_list_detectors::invoke(context, input).await,
        "ListFilters" | "list_filters" => op_list_filters::invoke(context, input).await,
        "ListMalwareProtectionPlans" | "list_malware_protection_plans" => op_list_malware_protection_plans::invoke(context, input).await,
        "ListPublishingDestinations" | "list_publishing_destinations" => op_list_publishing_destinations::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "guardduty"))),
    }
}
