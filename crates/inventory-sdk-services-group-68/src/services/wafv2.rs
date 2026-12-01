use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "wafv2/op_get_ip_set.rs"]
mod op_get_ip_set;
#[path = "wafv2/op_get_logging_configuration.rs"]
mod op_get_logging_configuration;
#[path = "wafv2/op_get_managed_rule_set.rs"]
mod op_get_managed_rule_set;
#[path = "wafv2/op_get_regex_pattern_set.rs"]
mod op_get_regex_pattern_set;
#[path = "wafv2/op_get_rule_group.rs"]
mod op_get_rule_group;
#[path = "wafv2/op_get_web_acl.rs"]
mod op_get_web_acl;
#[path = "wafv2/op_list_ip_sets.rs"]
mod op_list_ip_sets;
#[path = "wafv2/op_list_logging_configurations.rs"]
mod op_list_logging_configurations;
#[path = "wafv2/op_list_managed_rule_sets.rs"]
mod op_list_managed_rule_sets;
#[path = "wafv2/op_list_regex_pattern_sets.rs"]
mod op_list_regex_pattern_sets;
#[path = "wafv2/op_list_rule_groups.rs"]
mod op_list_rule_groups;
#[path = "wafv2/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;
#[path = "wafv2/op_list_web_acls.rs"]
mod op_list_web_acls;

fn client(context: &Context) -> Result<aws_sdk_wafv2::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_wafv2::Client>("aws_sdk_wafv2", context.max_body_bytes(), || {
        let config = aws_sdk_wafv2::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_wafv2::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetIPSet" | "get_ip_set" | "GetLoggingConfiguration" | "get_logging_configuration" | "GetManagedRuleSet" | "get_managed_rule_set" | "GetRegexPatternSet" | "get_regex_pattern_set" | "GetRuleGroup" | "get_rule_group" | "GetWebACL" | "get_web_acl" | "ListIPSets" | "list_ip_sets" | "ListLoggingConfigurations" | "list_logging_configurations" | "ListManagedRuleSets" | "list_managed_rule_sets" | "ListRegexPatternSets" | "list_regex_pattern_sets" | "ListRuleGroups" | "list_rule_groups" | "ListTagsForResource" | "list_tags_for_resource" | "ListWebACLs" | "list_web_acls")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetIPSet" | "get_ip_set" => op_get_ip_set::invoke(context, input).await,
        "GetLoggingConfiguration" | "get_logging_configuration" => op_get_logging_configuration::invoke(context, input).await,
        "GetManagedRuleSet" | "get_managed_rule_set" => op_get_managed_rule_set::invoke(context, input).await,
        "GetRegexPatternSet" | "get_regex_pattern_set" => op_get_regex_pattern_set::invoke(context, input).await,
        "GetRuleGroup" | "get_rule_group" => op_get_rule_group::invoke(context, input).await,
        "GetWebACL" | "get_web_acl" => op_get_web_acl::invoke(context, input).await,
        "ListIPSets" | "list_ip_sets" => op_list_ip_sets::invoke(context, input).await,
        "ListLoggingConfigurations" | "list_logging_configurations" => op_list_logging_configurations::invoke(context, input).await,
        "ListManagedRuleSets" | "list_managed_rule_sets" => op_list_managed_rule_sets::invoke(context, input).await,
        "ListRegexPatternSets" | "list_regex_pattern_sets" => op_list_regex_pattern_sets::invoke(context, input).await,
        "ListRuleGroups" | "list_rule_groups" => op_list_rule_groups::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        "ListWebACLs" | "list_web_acls" => op_list_web_acls::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "wafv2"))),
    }
}
