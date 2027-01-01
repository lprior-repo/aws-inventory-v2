use super::{Policy, bind, inventory, path, paths, token};
use crate::overlay::{
    FixedValue, Identity, NameError, OperationOverlay, Paginator, Scope, ServiceOverlay,
};

enum ClassicWaf {
    Account,
    Regional,
}

const MUTATING: &[&str] = &[
    "CreateByteMatchSet",
    "CreateGeoMatchSet",
    "CreateIPSet",
    "CreateRateBasedRule",
    "CreateRegexMatchSet",
    "CreateRegexPatternSet",
    "CreateRule",
    "CreateRuleGroup",
    "CreateSizeConstraintSet",
    "CreateSqlInjectionMatchSet",
    "CreateWebACL",
    "CreateWebACLMigrationStack",
    "CreateXssMatchSet",
    "DeleteByteMatchSet",
    "DeleteGeoMatchSet",
    "DeleteIPSet",
    "DeleteLoggingConfiguration",
    "DeletePermissionPolicy",
    "DeleteRateBasedRule",
    "DeleteRegexMatchSet",
    "DeleteRegexPatternSet",
    "DeleteRule",
    "DeleteRuleGroup",
    "DeleteSizeConstraintSet",
    "DeleteSqlInjectionMatchSet",
    "DeleteWebACL",
    "DeleteXssMatchSet",
    "PutLoggingConfiguration",
    "PutPermissionPolicy",
    "TagResource",
    "UntagResource",
    "UpdateByteMatchSet",
    "UpdateGeoMatchSet",
    "UpdateIPSet",
    "UpdateRateBasedRule",
    "UpdateRegexMatchSet",
    "UpdateRegexPatternSet",
    "UpdateRule",
    "UpdateRuleGroup",
    "UpdateSizeConstraintSet",
    "UpdateSqlInjectionMatchSet",
    "UpdateWebACL",
    "UpdateXssMatchSet",
];

const REGIONAL_MUTATING: &[&str] = &["AssociateWebACL", "DisassociateWebACL"];

const GET: &[(&str, &str, &str, &str, &[&str])] = &[
    (
        "GetByteMatchSet",
        "ByteMatchSet",
        "ByteMatchSetId",
        "ListByteMatchSets",
        &["ByteMatchSetId", "Name"],
    ),
    (
        "GetGeoMatchSet",
        "GeoMatchSet",
        "GeoMatchSetId",
        "ListGeoMatchSets",
        &["GeoMatchSetId", "Name"],
    ),
    (
        "GetIPSet",
        "IPSet",
        "IPSetId",
        "ListIPSets",
        &["IPSetId", "Name"],
    ),
    (
        "GetRateBasedRule",
        "Rule",
        "RuleId",
        "ListRateBasedRules",
        &["RuleId", "Name", "MetricName", "RateKey", "RateLimit"],
    ),
    (
        "GetRegexMatchSet",
        "RegexMatchSet",
        "RegexMatchSetId",
        "ListRegexMatchSets",
        &["RegexMatchSetId", "Name"],
    ),
    (
        "GetRegexPatternSet",
        "RegexPatternSet",
        "RegexPatternSetId",
        "ListRegexPatternSets",
        &["RegexPatternSetId", "Name"],
    ),
    (
        "GetRule",
        "Rule",
        "RuleId",
        "ListRules",
        &["RuleId", "Name", "MetricName"],
    ),
    (
        "GetRuleGroup",
        "RuleGroup",
        "RuleGroupId",
        "ListRuleGroups",
        &["RuleGroupId", "Name", "MetricName"],
    ),
    (
        "GetSizeConstraintSet",
        "SizeConstraintSet",
        "SizeConstraintSetId",
        "ListSizeConstraintSets",
        &["SizeConstraintSetId", "Name"],
    ),
    (
        "GetSqlInjectionMatchSet",
        "SqlInjectionMatchSet",
        "SqlInjectionMatchSetId",
        "ListSqlInjectionMatchSets",
        &["SqlInjectionMatchSetId", "Name"],
    ),
    (
        "GetWebACL",
        "WebACL",
        "WebACLId",
        "ListWebACLs",
        &["WebACLId", "Name", "MetricName", "WebACLArn"],
    ),
    (
        "GetXssMatchSet",
        "XssMatchSet",
        "XssMatchSetId",
        "ListXssMatchSets",
        &["XssMatchSetId", "Name"],
    ),
];

const LIST: &[(&str, &str, &str)] = &[
    ("ListByteMatchSets", "ByteMatchSets", "ByteMatchSetId"),
    ("ListGeoMatchSets", "GeoMatchSets", "GeoMatchSetId"),
    ("ListIPSets", "IPSets", "IPSetId"),
    ("ListRateBasedRules", "Rules", "RuleId"),
    ("ListRegexMatchSets", "RegexMatchSets", "RegexMatchSetId"),
    (
        "ListRegexPatternSets",
        "RegexPatternSets",
        "RegexPatternSetId",
    ),
    ("ListRuleGroups", "RuleGroups", "RuleGroupId"),
    ("ListRules", "Rules", "RuleId"),
    (
        "ListSizeConstraintSets",
        "SizeConstraintSets",
        "SizeConstraintSetId",
    ),
    (
        "ListSqlInjectionMatchSets",
        "SqlInjectionMatchSets",
        "SqlInjectionMatchSetId",
    ),
    ("ListWebACLs", "WebACLs", "WebACLId"),
    ("ListXssMatchSets", "XssMatchSets", "XssMatchSetId"),
];

const DEFERRED: &[(&[&str], Policy)] = &[
    (
        &[
            "GetChangeToken",
            "ListActivatedRulesInRuleGroup",
            "ListLoggingConfigurations",
            "ListSubscribedRuleGroups",
        ],
        Policy::Aggregate,
    ),
    (&["ListTagsForResource"], Policy::TagOnly),
    (&["GetChangeTokenStatus"], Policy::Missing("ChangeToken")),
    (&["GetLoggingConfiguration"], Policy::Missing("ResourceArn")),
    (&["GetPermissionPolicy"], Policy::Missing("ResourceArn")),
    (&["GetRateBasedRuleManagedKeys"], Policy::Missing("RuleId")),
    (
        &["GetSampledRequests"],
        Policy::Missing("WebAclId, RuleId, TimeWindow, MaxItems"),
    ),
];

const REGIONAL_DEFERRED: &[(&str, &str)] = &[
    ("GetWebACLForResource", "ResourceArn"),
    ("ListResourcesForWebACL", "WebACLId"),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    overlay_for(ClassicWaf::Account)
}

pub(super) fn regional_overlay() -> Result<ServiceOverlay, NameError> {
    overlay_for(ClassicWaf::Regional)
}

fn overlay_for(waf: ClassicWaf) -> Result<ServiceOverlay, NameError> {
    let (key, scope, regional) = match waf {
        ClassicWaf::Account => ("waf", Scope::Account, false),
        ClassicWaf::Regional => ("waf-regional", Scope::Region, true),
    };
    let mut operations = Vec::new();
    for name in MUTATING {
        operations.push((*name, Policy::Mutating.compile()));
    }
    if regional {
        for name in REGIONAL_MUTATING {
            operations.push((*name, Policy::Mutating.compile()));
        }
    }
    for &(names, ref policy) in DEFERRED {
        for name in names {
            operations.push((*name, policy.compile()));
        }
    }
    if regional {
        for &(name, fields) in REGIONAL_DEFERRED {
            operations.push((name, Policy::Missing(fields).compile()));
        }
    }
    for &(operation, output, current_key, list_operation, queryable) in GET {
        operations.push((
            operation,
            get(scope, output, current_key, list_operation, queryable)?,
        ));
    }
    for &(operation, output, current_key) in LIST {
        operations.push((operation, list(scope, output, current_key)?));
    }
    super::super::service(key, operations)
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
