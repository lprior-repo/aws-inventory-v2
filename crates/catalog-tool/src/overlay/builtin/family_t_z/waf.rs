use super::super::service;
use super::{bind, defer, deny, inventory, path, paths, token};
use crate::{
    classes::DenyReason,
    overlay::{
        FixedValue, Identity, NameError, OperationOverlay, Paginator, Scope, ServiceOverlay,
    },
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
        (
            "GetByteMatchSet",
            get(
                scope,
                "ByteMatchSet",
                "ByteMatchSetId",
                "ListByteMatchSets",
                &["ByteMatchSetId", "Name"],
            )?,
        ),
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
        (
            "GetGeoMatchSet",
            get(
                scope,
                "GeoMatchSet",
                "GeoMatchSetId",
                "ListGeoMatchSets",
                &["GeoMatchSetId", "Name"],
            )?,
        ),
        (
            "GetIPSet",
            get(
                scope,
                "IPSet",
                "IPSetId",
                "ListIPSets",
                &["IPSetId", "Name"],
            )?,
        ),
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
        (
            "GetRateBasedRule",
            get(
                scope,
                "Rule",
                "RuleId",
                "ListRateBasedRules",
                &["RuleId", "Name", "MetricName", "RateKey", "RateLimit"],
            )?,
        ),
        (
            "GetRateBasedRuleManagedKeys",
            defer(
                "Missing executable inventory binding for RuleId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
            ),
        ),
        (
            "GetRegexMatchSet",
            get(
                scope,
                "RegexMatchSet",
                "RegexMatchSetId",
                "ListRegexMatchSets",
                &["RegexMatchSetId", "Name"],
            )?,
        ),
        (
            "GetRegexPatternSet",
            get(
                scope,
                "RegexPatternSet",
                "RegexPatternSetId",
                "ListRegexPatternSets",
                &["RegexPatternSetId", "Name"],
            )?,
        ),
        (
            "GetRule",
            get(
                scope,
                "Rule",
                "RuleId",
                "ListRules",
                &["RuleId", "Name", "MetricName"],
            )?,
        ),
        (
            "GetRuleGroup",
            get(
                scope,
                "RuleGroup",
                "RuleGroupId",
                "ListRuleGroups",
                &["RuleGroupId", "Name", "MetricName"],
            )?,
        ),
        (
            "GetSampledRequests",
            defer(
                "Missing executable inventory binding for WebAclId, RuleId, TimeWindow, MaxItems: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
            ),
        ),
        (
            "GetSizeConstraintSet",
            get(
                scope,
                "SizeConstraintSet",
                "SizeConstraintSetId",
                "ListSizeConstraintSets",
                &["SizeConstraintSetId", "Name"],
            )?,
        ),
        (
            "GetSqlInjectionMatchSet",
            get(
                scope,
                "SqlInjectionMatchSet",
                "SqlInjectionMatchSetId",
                "ListSqlInjectionMatchSets",
                &["SqlInjectionMatchSetId", "Name"],
            )?,
        ),
        (
            "GetWebACL",
            get(
                scope,
                "WebACL",
                "WebACLId",
                "ListWebACLs",
                &["WebACLId", "Name", "MetricName", "WebACLArn"],
            )?,
        ),
        (
            "GetXssMatchSet",
            get(
                scope,
                "XssMatchSet",
                "XssMatchSetId",
                "ListXssMatchSets",
                &["XssMatchSetId", "Name"],
            )?,
        ),
        (
            "ListActivatedRulesInRuleGroup",
            defer(
                "The documented response is aggregate, reference, operational history, or a singleton without an exact returned resource identity; it is not an executable resource enumeration.",
            ),
        ),
        (
            "ListByteMatchSets",
            list(scope, "ByteMatchSets", "ByteMatchSetId")?,
        ),
        (
            "ListGeoMatchSets",
            list(scope, "GeoMatchSets", "GeoMatchSetId")?,
        ),
        ("ListIPSets", list(scope, "IPSets", "IPSetId")?),
        (
            "ListLoggingConfigurations",
            defer(
                "The documented response is aggregate, reference, operational history, or a singleton without an exact returned resource identity; it is not an executable resource enumeration.",
            ),
        ),
        ("ListRateBasedRules", list(scope, "Rules", "RuleId")?),
        (
            "ListRegexMatchSets",
            list(scope, "RegexMatchSets", "RegexMatchSetId")?,
        ),
        (
            "ListRegexPatternSets",
            list(scope, "RegexPatternSets", "RegexPatternSetId")?,
        ),
        ("ListRuleGroups", list(scope, "RuleGroups", "RuleGroupId")?),
        ("ListRules", list(scope, "Rules", "RuleId")?),
        (
            "ListSizeConstraintSets",
            list(scope, "SizeConstraintSets", "SizeConstraintSetId")?,
        ),
        (
            "ListSqlInjectionMatchSets",
            list(scope, "SqlInjectionMatchSets", "SqlInjectionMatchSetId")?,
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
        ("ListWebACLs", list(scope, "WebACLs", "WebACLId")?),
        (
            "ListXssMatchSets",
            list(scope, "XssMatchSets", "XssMatchSetId")?,
        ),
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

fn get(
    scope: Scope,
    output: &str,
    key: &str,
    list_operation: &str,
    queryable: &[&str],
) -> Result<OperationOverlay, NameError> {
    let mut operation = inventory(
        output,
        Identity::Key(paths(&[key])?),
        Paginator::None,
        scope,
    )?;
    operation.queryable = paths(queryable)?;
    bind(&mut operation, key, list_operation, key)?;
    Ok(operation)
}

fn list(scope: Scope, output: &str, key: &str) -> Result<OperationOverlay, NameError> {
    let mut operation = inventory(
        output,
        Identity::Key(paths(&[key])?),
        token("NextMarker", "NextMarker")?,
        scope,
    )?;
    operation.queryable = paths(&[key, "Name"])?;
    operation
        .fixed
        .insert(path("Limit")?, FixedValue::Integer(100));
    Ok(operation)
}
