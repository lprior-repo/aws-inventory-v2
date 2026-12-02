use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "cloudwatch-logs" => {
        "DescribeLookupTables" => "AWS::ApiOnly::LogsLookupTable",
        "DescribeMetricFilters" => "AWS::Logs::MetricFilter",
        "DescribeResourcePolicies" => "AWS::Logs::ResourcePolicy",
        "DescribeSubscriptionFilters" => "AWS::Logs::SubscriptionFilter",
        "ListIntegrations" => "AWS::Logs::Integration",
        "ListLogAnomalyDetectors" => "AWS::Logs::LogAnomalyDetector",
        "ListScheduledQueries" => "AWS::Logs::ScheduledQuery",
    },
    "cloudwatchomni" => {
        "GetIntelligenceConfiguration" => "AWS::ApiOnly::CloudWatchOmniIntelligenceConfiguration",
        "ListAccessGrants" => "AWS::ApiOnly::CloudWatchOmniAccessGrant",
        "ListDomains" => "AWS::ApiOnly::CloudWatchOmniDomain",
        "ListIntegrations" => "AWS::ApiOnly::CloudWatchOmniIntegration",
        "ListSpaces" => "AWS::ApiOnly::CloudWatchOmniSpace",
        "ListViews" => "AWS::ApiOnly::CloudWatchOmniView",
    },
    "codeartifact" => {
        "DescribeDomain" => "AWS::CodeArtifact::Domain",
        "DescribeRepository" => "AWS::CodeArtifact::Repository",
        "ListDomains" => "AWS::CodeArtifact::Domain",
        "ListRepositories" => "AWS::CodeArtifact::Repository",
    },
    "codebuild" => {
        "ListBuildBatches" => "AWS::ApiOnly::CodeBuildBuildBatch",
        "ListBuilds" => "AWS::ApiOnly::CodeBuildBuild",
        "ListFleets" => "AWS::CodeBuild::Fleet",
    },
];
