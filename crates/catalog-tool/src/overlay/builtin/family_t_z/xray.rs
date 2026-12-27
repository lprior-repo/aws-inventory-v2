use super::rows::{BindingSpec, NEXT, Row};

const ROWS: &[Row] = plans! {
    GetGroup => "Group", Arn("GroupARN"), GROUP_FIELDS,
        bindings: &[BindingSpec::same("GroupARN", "GetGroups")];
    GetGroups => "Groups", Arn("GroupARN"), GROUP_FIELDS, tokens: NEXT;
    GetIndexingRules => "IndexingRules", Key(&["Name"]), &["Name"], tokens: NEXT;
    GetSamplingRules => "SamplingRuleRecords", Arn("SamplingRule.RuleARN"),
        &["SamplingRule.RuleARN", "SamplingRule.RuleName"], tokens: NEXT;
    ListResourcePolicies => "ResourcePolicies", Key(&["PolicyName"]),
        &["PolicyName", "PolicyDocument", "PolicyRevisionId"], tokens: NEXT;
};

reviewed_service! {
    "xray", ROWS;
    Content => "BatchGetTraces GetInsight GetInsightEvents GetInsightImpactGraph GetInsightSummaries GetRetrievedTracesGraph GetServiceGraph GetTimeSeriesServiceStatistics GetTraceGraph GetTraceSummaries ListRetrievedTraces";
    Mutating => "CancelTraceRetrieval CreateGroup CreateSamplingRule DeleteGroup DeleteResourcePolicy DeleteSamplingRule PutEncryptionConfig PutResourcePolicy PutTelemetryRecords PutTraceSegments StartTraceRetrieval TagResource UntagResource UpdateGroup UpdateIndexingRule UpdateSamplingRule UpdateTraceSegmentDestination";
    Aggregate => "GetEncryptionConfig GetSamplingStatisticSummaries GetTraceSegmentDestination";
    Missing("SamplingStatisticsDocuments") => "GetSamplingTargets";
    TagOnly => "ListTagsForResource";
}

const GROUP_FIELDS: &[&str] = &["GroupName", "GroupARN", "FilterExpression"];
