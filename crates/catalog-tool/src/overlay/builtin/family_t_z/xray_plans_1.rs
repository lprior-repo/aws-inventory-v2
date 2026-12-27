use super::rows::{BindingSpec, Row};
use crate::overlay::{NameError, OperationOverlay};

const ROWS: &[Row] = &[
    Row::arn(
        "GetGroup",
        "Group",
        "GroupARN",
        None,
        &["GroupName", "GroupARN", "FilterExpression"],
    )
    .bind(&[BindingSpec::From("GroupARN", "GetGroups", "GroupARN")]),
    Row::arn(
        "GetGroups",
        "Groups",
        "GroupARN",
        Some(("NextToken", "NextToken")),
        &["GroupName", "GroupARN", "FilterExpression"],
    ),
    Row::key(
        "GetIndexingRules",
        "IndexingRules",
        &["Name"],
        Some(("NextToken", "NextToken")),
        &["Name"],
    ),
    Row::arn(
        "GetSamplingRules",
        "SamplingRuleRecords",
        "SamplingRule.RuleARN",
        Some(("NextToken", "NextToken")),
        &["SamplingRule.RuleARN", "SamplingRule.RuleName"],
    ),
    Row::key(
        "ListResourcePolicies",
        "ResourcePolicies",
        &["PolicyName"],
        Some(("NextToken", "NextToken")),
        &["PolicyName", "PolicyDocument", "PolicyRevisionId"],
    ),
];

pub(super) fn plans() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    super::rows::compiled(ROWS)
}
