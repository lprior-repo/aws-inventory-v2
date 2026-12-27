use super::rows::{NEXT, Row};

pub(super) const ROWS: &[Row] = &[
    Row::get_arn(
        "GetGroup",
        "Group",
        "GroupARN",
        &["GroupName", "GroupARN", "FilterExpression"],
    )
    .same("GroupARN", "GetGroups"),
    Row::arn(
        "GetGroups",
        "Groups",
        "GroupARN",
        NEXT,
        &["GroupName", "GroupARN", "FilterExpression"],
    ),
    Row::key(
        "GetIndexingRules",
        "IndexingRules",
        &["Name"],
        NEXT,
        &["Name"],
    ),
    Row::arn(
        "GetSamplingRules",
        "SamplingRuleRecords",
        "SamplingRule.RuleARN",
        NEXT,
        &["SamplingRule.RuleARN", "SamplingRule.RuleName"],
    ),
    Row::key(
        "ListResourcePolicies",
        "ResourcePolicies",
        &["PolicyName"],
        NEXT,
        &["PolicyName", "PolicyDocument", "PolicyRevisionId"],
    ),
];
