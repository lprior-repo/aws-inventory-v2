use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "GetByteMatchSet" | "get_byte_match_set" | "GetGeoMatchSet" | "get_geo_match_set" | "GetIPSet" | "get_ip_set" | "GetRateBasedRule" | "get_rate_based_rule" | "GetRegexMatchSet" | "get_regex_match_set" | "GetRegexPatternSet" | "get_regex_pattern_set" | "GetRule" | "get_rule" | "GetRuleGroup" | "get_rule_group" | "GetSizeConstraintSet" | "get_size_constraint_set" | "GetSqlInjectionMatchSet" | "get_sql_injection_match_set" | "GetWebACL" | "get_web_acl" | "GetXssMatchSet" | "get_xss_match_set" | "ListByteMatchSets" | "list_byte_match_sets" | "ListGeoMatchSets" | "list_geo_match_sets" | "ListIPSets" | "list_ip_sets" | "ListLoggingConfigurations" | "list_logging_configurations" | "ListRateBasedRules" | "list_rate_based_rules" | "ListRegexMatchSets" | "list_regex_match_sets" | "ListRegexPatternSets" | "list_regex_pattern_sets" | "ListResourcesForWebACL" | "list_resources_for_web_acl" | "ListRuleGroups" | "list_rule_groups" | "ListRules" | "list_rules" | "ListSizeConstraintSets" | "list_size_constraint_sets" | "ListSqlInjectionMatchSets" | "list_sql_injection_match_sets" | "ListWebACLs" | "list_web_acls" | "ListXssMatchSets" | "list_xss_match_sets")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetByteMatchSet" | "get_byte_match_set" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_byte_match_set::invoke(context, input)); future.await }
        "GetGeoMatchSet" | "get_geo_match_set" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_geo_match_set::invoke(context, input)); future.await }
        "GetIPSet" | "get_ip_set" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_ip_set::invoke(context, input)); future.await }
        "GetRateBasedRule" | "get_rate_based_rule" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_rate_based_rule::invoke(context, input)); future.await }
        "GetRegexMatchSet" | "get_regex_match_set" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_regex_match_set::invoke(context, input)); future.await }
        "GetRegexPatternSet" | "get_regex_pattern_set" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_regex_pattern_set::invoke(context, input)); future.await }
        "GetRule" | "get_rule" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_rule::invoke(context, input)); future.await }
        "GetRuleGroup" | "get_rule_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_rule_group::invoke(context, input)); future.await }
        "GetSizeConstraintSet" | "get_size_constraint_set" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_size_constraint_set::invoke(context, input)); future.await }
        "GetSqlInjectionMatchSet" | "get_sql_injection_match_set" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_sql_injection_match_set::invoke(context, input)); future.await }
        "GetWebACL" | "get_web_acl" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_web_acl::invoke(context, input)); future.await }
        "GetXssMatchSet" | "get_xss_match_set" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_xss_match_set::invoke(context, input)); future.await }
        "ListByteMatchSets" | "list_byte_match_sets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_byte_match_sets::invoke(context, input)); future.await }
        "ListGeoMatchSets" | "list_geo_match_sets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_geo_match_sets::invoke(context, input)); future.await }
        "ListIPSets" | "list_ip_sets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_ip_sets::invoke(context, input)); future.await }
        "ListLoggingConfigurations" | "list_logging_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_logging_configurations::invoke(context, input)); future.await }
        "ListRateBasedRules" | "list_rate_based_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_rate_based_rules::invoke(context, input)); future.await }
        "ListRegexMatchSets" | "list_regex_match_sets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_regex_match_sets::invoke(context, input)); future.await }
        "ListRegexPatternSets" | "list_regex_pattern_sets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_regex_pattern_sets::invoke(context, input)); future.await }
        "ListResourcesForWebACL" | "list_resources_for_web_acl" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resources_for_web_acl::invoke(context, input)); future.await }
        "ListRuleGroups" | "list_rule_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_rule_groups::invoke(context, input)); future.await }
        "ListRules" | "list_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_rules::invoke(context, input)); future.await }
        "ListSizeConstraintSets" | "list_size_constraint_sets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_size_constraint_sets::invoke(context, input)); future.await }
        "ListSqlInjectionMatchSets" | "list_sql_injection_match_sets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_sql_injection_match_sets::invoke(context, input)); future.await }
        "ListWebACLs" | "list_web_acls" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_web_acls::invoke(context, input)); future.await }
        "ListXssMatchSets" | "list_xss_match_sets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_xss_match_sets::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "waf-regional"))),
    }
}
