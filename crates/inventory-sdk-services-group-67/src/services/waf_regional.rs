use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "waf_regional/op_get_byte_match_set.rs"]
mod op_get_byte_match_set;
#[path = "waf_regional/op_get_geo_match_set.rs"]
mod op_get_geo_match_set;
#[path = "waf_regional/op_get_ip_set.rs"]
mod op_get_ip_set;
#[path = "waf_regional/op_get_rate_based_rule.rs"]
mod op_get_rate_based_rule;
#[path = "waf_regional/op_get_regex_match_set.rs"]
mod op_get_regex_match_set;
#[path = "waf_regional/op_get_regex_pattern_set.rs"]
mod op_get_regex_pattern_set;
#[path = "waf_regional/op_get_rule.rs"]
mod op_get_rule;
#[path = "waf_regional/op_get_rule_group.rs"]
mod op_get_rule_group;
#[path = "waf_regional/op_get_size_constraint_set.rs"]
mod op_get_size_constraint_set;
#[path = "waf_regional/op_get_sql_injection_match_set.rs"]
mod op_get_sql_injection_match_set;
#[path = "waf_regional/op_get_web_acl.rs"]
mod op_get_web_acl;
#[path = "waf_regional/op_get_xss_match_set.rs"]
mod op_get_xss_match_set;
#[path = "waf_regional/op_list_byte_match_sets.rs"]
mod op_list_byte_match_sets;
#[path = "waf_regional/op_list_geo_match_sets.rs"]
mod op_list_geo_match_sets;
#[path = "waf_regional/op_list_ip_sets.rs"]
mod op_list_ip_sets;
#[path = "waf_regional/op_list_logging_configurations.rs"]
mod op_list_logging_configurations;
#[path = "waf_regional/op_list_rate_based_rules.rs"]
mod op_list_rate_based_rules;
#[path = "waf_regional/op_list_regex_match_sets.rs"]
mod op_list_regex_match_sets;
#[path = "waf_regional/op_list_regex_pattern_sets.rs"]
mod op_list_regex_pattern_sets;
#[path = "waf_regional/op_list_resources_for_web_acl.rs"]
mod op_list_resources_for_web_acl;
#[path = "waf_regional/op_list_rule_groups.rs"]
mod op_list_rule_groups;
#[path = "waf_regional/op_list_rules.rs"]
mod op_list_rules;
#[path = "waf_regional/op_list_size_constraint_sets.rs"]
mod op_list_size_constraint_sets;
#[path = "waf_regional/op_list_sql_injection_match_sets.rs"]
mod op_list_sql_injection_match_sets;
#[path = "waf_regional/op_list_web_acls.rs"]
mod op_list_web_acls;
#[path = "waf_regional/op_list_xss_match_sets.rs"]
mod op_list_xss_match_sets;

fn client(context: &Context) -> Result<aws_sdk_wafregional::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_wafregional::Client>("aws_sdk_wafregional", context.max_body_bytes(), || {
        let config = aws_sdk_wafregional::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_wafregional::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "GetByteMatchSet" | "get_byte_match_set" => true,
        "GetGeoMatchSet" | "get_geo_match_set" => true,
        "GetIPSet" | "get_ip_set" => true,
        "GetRateBasedRule" | "get_rate_based_rule" => true,
        "GetRegexMatchSet" | "get_regex_match_set" => true,
        "GetRegexPatternSet" | "get_regex_pattern_set" => true,
        "GetRule" | "get_rule" => true,
        "GetRuleGroup" | "get_rule_group" => true,
        "GetSizeConstraintSet" | "get_size_constraint_set" => true,
        "GetSqlInjectionMatchSet" | "get_sql_injection_match_set" => true,
        "GetWebACL" | "get_web_acl" => true,
        "GetXssMatchSet" | "get_xss_match_set" => true,
        "ListByteMatchSets" | "list_byte_match_sets" => true,
        "ListGeoMatchSets" | "list_geo_match_sets" => true,
        "ListIPSets" | "list_ip_sets" => true,
        "ListLoggingConfigurations" | "list_logging_configurations" => true,
        "ListRateBasedRules" | "list_rate_based_rules" => true,
        "ListRegexMatchSets" | "list_regex_match_sets" => true,
        "ListRegexPatternSets" | "list_regex_pattern_sets" => true,
        "ListResourcesForWebACL" | "list_resources_for_web_acl" => true,
        "ListRuleGroups" | "list_rule_groups" => true,
        "ListRules" | "list_rules" => true,
        "ListSizeConstraintSets" | "list_size_constraint_sets" => true,
        "ListSqlInjectionMatchSets" | "list_sql_injection_match_sets" => true,
        "ListWebACLs" | "list_web_acls" => true,
        "ListXssMatchSets" | "list_xss_match_sets" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetByteMatchSet" | "get_byte_match_set" => op_get_byte_match_set::invoke(context, input).await,
        "GetGeoMatchSet" | "get_geo_match_set" => op_get_geo_match_set::invoke(context, input).await,
        "GetIPSet" | "get_ip_set" => op_get_ip_set::invoke(context, input).await,
        "GetRateBasedRule" | "get_rate_based_rule" => op_get_rate_based_rule::invoke(context, input).await,
        "GetRegexMatchSet" | "get_regex_match_set" => op_get_regex_match_set::invoke(context, input).await,
        "GetRegexPatternSet" | "get_regex_pattern_set" => op_get_regex_pattern_set::invoke(context, input).await,
        "GetRule" | "get_rule" => op_get_rule::invoke(context, input).await,
        "GetRuleGroup" | "get_rule_group" => op_get_rule_group::invoke(context, input).await,
        "GetSizeConstraintSet" | "get_size_constraint_set" => op_get_size_constraint_set::invoke(context, input).await,
        "GetSqlInjectionMatchSet" | "get_sql_injection_match_set" => op_get_sql_injection_match_set::invoke(context, input).await,
        "GetWebACL" | "get_web_acl" => op_get_web_acl::invoke(context, input).await,
        "GetXssMatchSet" | "get_xss_match_set" => op_get_xss_match_set::invoke(context, input).await,
        "ListByteMatchSets" | "list_byte_match_sets" => op_list_byte_match_sets::invoke(context, input).await,
        "ListGeoMatchSets" | "list_geo_match_sets" => op_list_geo_match_sets::invoke(context, input).await,
        "ListIPSets" | "list_ip_sets" => op_list_ip_sets::invoke(context, input).await,
        "ListLoggingConfigurations" | "list_logging_configurations" => op_list_logging_configurations::invoke(context, input).await,
        "ListRateBasedRules" | "list_rate_based_rules" => op_list_rate_based_rules::invoke(context, input).await,
        "ListRegexMatchSets" | "list_regex_match_sets" => op_list_regex_match_sets::invoke(context, input).await,
        "ListRegexPatternSets" | "list_regex_pattern_sets" => op_list_regex_pattern_sets::invoke(context, input).await,
        "ListResourcesForWebACL" | "list_resources_for_web_acl" => op_list_resources_for_web_acl::invoke(context, input).await,
        "ListRuleGroups" | "list_rule_groups" => op_list_rule_groups::invoke(context, input).await,
        "ListRules" | "list_rules" => op_list_rules::invoke(context, input).await,
        "ListSizeConstraintSets" | "list_size_constraint_sets" => op_list_size_constraint_sets::invoke(context, input).await,
        "ListSqlInjectionMatchSets" | "list_sql_injection_match_sets" => op_list_sql_injection_match_sets::invoke(context, input).await,
        "ListWebACLs" | "list_web_acls" => op_list_web_acls::invoke(context, input).await,
        "ListXssMatchSets" | "list_xss_match_sets" => op_list_xss_match_sets::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "waf-regional"))),
    }
}
