use super::super::service;
use super::{defer, deny, waf_plans_1, waf_plans_2};
use crate::{
    classes::DenyReason,
    overlay::{NameError, Scope, ServiceOverlay},
};

enum ClassicWaf {
    Account,
    Regional,
}

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    overlay_for(ClassicWaf::Account)
}

pub(super) fn regional_overlay() -> Result<ServiceOverlay, NameError> {
    overlay_for(ClassicWaf::Regional)
}

fn overlay_for(waf: ClassicWaf) -> Result<ServiceOverlay, NameError> {
    let (key, scope) = match waf {
        ClassicWaf::Account => ("waf", Scope::Account),
        ClassicWaf::Regional => ("waf-regional", Scope::Region),
    };
    let mut operations = vec![
        ("CreateByteMatchSet", deny(DenyReason::Mutating)),
        ("CreateGeoMatchSet", deny(DenyReason::Mutating)),
        ("CreateIPSet", deny(DenyReason::Mutating)),
        ("CreateRateBasedRule", deny(DenyReason::Mutating)),
        ("CreateRegexMatchSet", deny(DenyReason::Mutating)),
        ("CreateRegexPatternSet", deny(DenyReason::Mutating)),
        ("CreateRule", deny(DenyReason::Mutating)),
        ("CreateRuleGroup", deny(DenyReason::Mutating)),
        ("CreateSizeConstraintSet", deny(DenyReason::Mutating)),
        ("CreateSqlInjectionMatchSet", deny(DenyReason::Mutating)),
        ("CreateWebACL", deny(DenyReason::Mutating)),
        ("CreateWebACLMigrationStack", deny(DenyReason::Mutating)),
        ("CreateXssMatchSet", deny(DenyReason::Mutating)),
        ("DeleteByteMatchSet", deny(DenyReason::Mutating)),
        ("DeleteGeoMatchSet", deny(DenyReason::Mutating)),
        ("DeleteIPSet", deny(DenyReason::Mutating)),
        ("DeleteLoggingConfiguration", deny(DenyReason::Mutating)),
        ("DeletePermissionPolicy", deny(DenyReason::Mutating)),
        ("DeleteRateBasedRule", deny(DenyReason::Mutating)),
        ("DeleteRegexMatchSet", deny(DenyReason::Mutating)),
        ("DeleteRegexPatternSet", deny(DenyReason::Mutating)),
        ("DeleteRule", deny(DenyReason::Mutating)),
        ("DeleteRuleGroup", deny(DenyReason::Mutating)),
        ("DeleteSizeConstraintSet", deny(DenyReason::Mutating)),
        ("DeleteSqlInjectionMatchSet", deny(DenyReason::Mutating)),
        ("DeleteWebACL", deny(DenyReason::Mutating)),
        ("DeleteXssMatchSet", deny(DenyReason::Mutating)),
        ("GetByteMatchSet", waf_plans_1::get_byte_match_set(scope)?),
        (
            "GetChangeToken",
            defer(
                "The documented response is aggregate, reference, operational history, or a singleton without an exact returned resource identity; it is not an executable resource enumeration.",
            ),
        ),
        (
            "GetChangeTokenStatus",
            defer(
                "Missing executable inventory binding for ChangeToken: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
            ),
        ),
        ("GetGeoMatchSet", waf_plans_1::get_geo_match_set(scope)?),
        ("GetIPSet", waf_plans_1::get_ip_set(scope)?),
        (
            "GetLoggingConfiguration",
            defer(
                "Missing executable inventory binding for ResourceArn: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
            ),
        ),
        (
            "GetPermissionPolicy",
            defer(
                "Missing executable inventory binding for ResourceArn: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
            ),
        ),
        ("GetRateBasedRule", waf_plans_1::get_rate_based_rule(scope)?),
        (
            "GetRateBasedRuleManagedKeys",
            defer(
                "Missing executable inventory binding for RuleId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
            ),
        ),
        ("GetRegexMatchSet", waf_plans_1::get_regex_match_set(scope)?),
        (
            "GetRegexPatternSet",
            waf_plans_1::get_regex_pattern_set(scope)?,
        ),
        ("GetRule", waf_plans_1::get_rule(scope)?),
        ("GetRuleGroup", waf_plans_1::get_rule_group(scope)?),
        (
            "GetSampledRequests",
            defer(
                "Missing executable inventory binding for WebAclId, RuleId, TimeWindow, MaxItems: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
            ),
        ),
        (
            "GetSizeConstraintSet",
            waf_plans_1::get_size_constraint_set(scope)?,
        ),
        (
            "GetSqlInjectionMatchSet",
            waf_plans_1::get_sql_injection_match_set(scope)?,
        ),
        ("GetWebACL", waf_plans_1::get_web_acl(scope)?),
        ("GetXssMatchSet", waf_plans_1::get_xss_match_set(scope)?),
        (
            "ListActivatedRulesInRuleGroup",
            defer(
                "The documented response is aggregate, reference, operational history, or a singleton without an exact returned resource identity; it is not an executable resource enumeration.",
            ),
        ),
        (
            "ListByteMatchSets",
            waf_plans_1::list_byte_match_sets(scope)?,
        ),
        ("ListGeoMatchSets", waf_plans_1::list_geo_match_sets(scope)?),
        ("ListIPSets", waf_plans_1::list_ip_sets(scope)?),
        (
            "ListLoggingConfigurations",
            defer(
                "The documented response is aggregate, reference, operational history, or a singleton without an exact returned resource identity; it is not an executable resource enumeration.",
            ),
        ),
        (
            "ListRateBasedRules",
            waf_plans_1::list_rate_based_rules(scope)?,
        ),
        (
            "ListRegexMatchSets",
            waf_plans_2::list_regex_match_sets(scope)?,
        ),
        (
            "ListRegexPatternSets",
            waf_plans_2::list_regex_pattern_sets(scope)?,
        ),
        ("ListRuleGroups", waf_plans_2::list_rule_groups(scope)?),
        ("ListRules", waf_plans_2::list_rules(scope)?),
        (
            "ListSizeConstraintSets",
            waf_plans_2::list_size_constraint_sets(scope)?,
        ),
        (
            "ListSqlInjectionMatchSets",
            waf_plans_2::list_sql_injection_match_sets(scope)?,
        ),
        (
            "ListSubscribedRuleGroups",
            defer(
                "The documented response is aggregate, reference, operational history, or a singleton without an exact returned resource identity; it is not an executable resource enumeration.",
            ),
        ),
        (
            "ListTagsForResource",
            defer(
                "Tag-only response omits the resource identity; the runtime does not yet merge bound-parent identity into complete tag-only observations.",
            ),
        ),
        ("ListWebACLs", waf_plans_2::list_web_ac_ls(scope)?),
        ("ListXssMatchSets", waf_plans_2::list_xss_match_sets(scope)?),
        ("PutLoggingConfiguration", deny(DenyReason::Mutating)),
        ("PutPermissionPolicy", deny(DenyReason::Mutating)),
        ("TagResource", deny(DenyReason::Mutating)),
        ("UntagResource", deny(DenyReason::Mutating)),
        ("UpdateByteMatchSet", deny(DenyReason::Mutating)),
        ("UpdateGeoMatchSet", deny(DenyReason::Mutating)),
        ("UpdateIPSet", deny(DenyReason::Mutating)),
        ("UpdateRateBasedRule", deny(DenyReason::Mutating)),
        ("UpdateRegexMatchSet", deny(DenyReason::Mutating)),
        ("UpdateRegexPatternSet", deny(DenyReason::Mutating)),
        ("UpdateRule", deny(DenyReason::Mutating)),
        ("UpdateRuleGroup", deny(DenyReason::Mutating)),
        ("UpdateSizeConstraintSet", deny(DenyReason::Mutating)),
        ("UpdateSqlInjectionMatchSet", deny(DenyReason::Mutating)),
        ("UpdateWebACL", deny(DenyReason::Mutating)),
        ("UpdateXssMatchSet", deny(DenyReason::Mutating)),
    ];
    if matches!(waf, ClassicWaf::Regional) {
        operations.extend([
("AssociateWebACL",deny(DenyReason::Mutating)),
("DisassociateWebACL",deny(DenyReason::Mutating)),
("GetWebACLForResource",defer(
                    "Missing executable inventory binding for ResourceArn: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                )),
("ListResourcesForWebACL",defer(
                    "Missing executable inventory binding for WebACLId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                )),
        ]);
    }
    service(key, operations)
}
