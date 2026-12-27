use super::rows::{BindingSpec, NEXT, Row};

pub(super) const ROWS: &[Row] = plans! {
    GetGroup => "Group", Arn("GroupARN"), GROUP_FIELDS,
        bindings: &[BindingSpec::same("GroupARN", "GetGroups")];
    GetGroups => "Groups", Arn("GroupARN"), GROUP_FIELDS, tokens: NEXT;
    GetIndexingRules => "IndexingRules", Key(&["Name"]), &["Name"], tokens: NEXT;
    GetSamplingRules => "SamplingRuleRecords", Arn("SamplingRule.RuleARN"),
        &["SamplingRule.RuleARN", "SamplingRule.RuleName"], tokens: NEXT;
    ListResourcePolicies => "ResourcePolicies", Key(&["PolicyName"]),
        &["PolicyName", "PolicyDocument", "PolicyRevisionId"], tokens: NEXT;
};

const GROUP_FIELDS: &[&str] = &["GroupName", "GroupARN", "FilterExpression"];
