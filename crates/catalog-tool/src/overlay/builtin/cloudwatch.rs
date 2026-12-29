use super::lowering::{arn, cursor, from_binding, operations, plan};
use super::path;
use crate::overlay::{
    FixedValue, Identity, IdentityBranch, IdentityChoice, IdentityField, IdentityLeaf,
    IdentityPredicate, ItemSelector, Paginator, ResourceEmission,
};

super::lowering::reviewed_service! {
    "cloudwatch", "2026-11-15", "Automated Sol model review";
    plans operations! {
        "DescribeAnomalyDetectors" => plan!(
            Enumerate Region "AnomalyDetectors", Identity::Choice(IdentityChoice::Discriminated(vec![
                IdentityBranch::new(
                    IdentityPredicate::Present(path("AnomalyDetectorId")?),
                    IdentityLeaf::Key(vec![path("AnomalyDetectorId")?]),
                )?,
                IdentityBranch::new(
                    IdentityPredicate::Present(path("SingleMetricAnomalyDetector")?),
                    IdentityLeaf::Fields(vec![
                        IdentityField::SelectedDigest(path("SingleMetricAnomalyDetector")?),
                    ]),
                )?,
                IdentityBranch::new(
                    IdentityPredicate::Present(path("MetricMathAnomalyDetector")?),
                    IdentityLeaf::Fields(vec![IdentityField::SelectedDigest(path("MetricMathAnomalyDetector")?)]),
                )?,
            ])), cursor("NextToken", "NextToken")?,
            page_size: Some(100),
            exclude_from_hash: vec![path("StateValue")?],
            queryable: vec![path("AnomalyDetectorId")?, path("Namespace")?, path("MetricName")?, path("Stat")?],
            fixed: [(path("AnomalyDetectorTypes")?, FixedValue::Strings(vec!["SINGLE_METRIC".to_owned(), "METRIC_MATH".to_owned()]))].into_iter().collect()),
        "DescribeInsightRules" => plan!(
            Enumerate Region "InsightRules", Identity::Template("arn:{partition}:cloudwatch:{region}:{account}:insight-rule/{Name}".to_owned()), cursor("NextToken", "NextToken")?,
            page_size: Some(500),
            queryable: vec![path("Name")?, path("State")?, path("ManagedRule")?, path("ApplyOnTransformedLogs")?]),
        "ListAlarmMuteRules" => plan!(
            Enumerate Region "AlarmMuteRuleSummaries", arn("AlarmMuteRuleArn")?, cursor("NextToken", "NextToken")?,
            page_size: Some(100),
            exclude_from_hash: vec![path("Status")?, path("LastUpdatedTimestamp")?],
            queryable: vec![path("AlarmMuteRuleArn")?, path("MuteType")?]),
        "ListDashboards" => plan!(
            Enumerate Account "DashboardEntries", arn("DashboardArn")?, cursor("NextToken", "NextToken")?,
            exclude_from_hash: vec![path("LastModified")?],
            queryable: vec![path("DashboardName")?, path("DashboardArn")?, path("Size")?]),
        "GetDashboard" => plan!(Expand Account "$", arn("DashboardArn")?, Paginator::None,
            queryable: vec![path("DashboardName")?, path("DashboardArn")?],
            bind: from_binding("DashboardName", "ListDashboards", "DashboardName")?),
        "GetDataset" => plan!(Enumerate Region "$", arn("Arn")?, Paginator::None,
            queryable: vec![path("DatasetId")?, path("Arn")?, path("KmsKeyArn")?],
            fixed: [(path("DatasetIdentifier")?, FixedValue::String("default".to_owned()))].into_iter().collect()),
        "GetOTelEnrichment" => plan!(
            Enumerate Region "$", Identity::Template("cloudwatch:otel-enrichment:{partition}:{account}:{region}".to_owned()), Paginator::None,
            exclude_from_hash: vec![path("CreatedAt")?, path("UpdatedAt")?],
            queryable: vec![path("Status")?]),
        "ListMetricDataQueryDefinitions" => plan!(
            Enumerate Region "Items", Identity::Template("arn:{partition}:cloudwatch:{region}:{account}:metric-query-definition/{Id}".to_owned()), cursor("NextToken", "NextToken")?,
            page_size: Some(100),
            exclude_from_hash: vec![path("UpdatedAt")?],
            queryable: vec![path("Id")?, path("Path")?, path("Type")?]),
        "ListMetricStreams" => plan!(Enumerate Region "Entries", arn("Arn")?, cursor("NextToken", "NextToken")?,
            page_size: Some(500),
            exclude_from_hash: vec![path("CreationDate")?, path("LastUpdateDate")?],
            queryable: vec![path("Arn")?, path("Name")?, path("FirehoseArn")?, path("State")?, path("OutputFormat")?]),
        "GetMetricStream" => plan!(Expand Region "$", arn("Arn")?, Paginator::None,
            exclude_from_hash: vec![path("CreationDate")?, path("LastUpdateDate")?],
            queryable: vec![path("Arn")?, path("Name")?, path("FirehoseArn")?, path("RoleArn")?, path("State")?, path("OutputFormat")?],
            bind: from_binding("Name", "ListMetricStreams", "Name")?),
        "DescribeAlarms" => plan!(
            Enumerate Region "MetricAlarms", arn("AlarmArn")?, cursor("NextToken", "NextToken")?,
            fixed: [(path("AlarmTypes")?, FixedValue::Strings(vec!["MetricAlarm".to_owned(), "CompositeAlarm".to_owned(), "LogAlarm".to_owned()]))].into(),
            additional_resources: vec![
            ResourceEmission::new("composite_alarms", ItemSelector::parse("CompositeAlarms")?, arn("AlarmArn")?),
            ResourceEmission::new("log_alarms", ItemSelector::parse("LogAlarms")?, arn("AlarmArn")?),
            ],
            exclude_response_members: vec![
                path("MetricAlarms.StateReason")?, path("MetricAlarms.StateReasonData")?,
                path("CompositeAlarms.StateReason")?, path("CompositeAlarms.StateReasonData")?,
                path("LogAlarms.StateReason")?, path("LogAlarms.StateReasonData")?,
                path("LogAlarms.ScheduledQueryConfiguration")?,
        ]),
    }?;
    deny {
        Content => [
            DescribeAlarmContributors, DescribeAlarmHistory, GetInsightRuleReport,
            GetMetricStatistics, GetMetricWidgetImage,
        ],
        Mutating => [
            AssociateDatasetKmsKey, CreateResourceMetricsConfiguration, DeleteAlarmMuteRule,
            DeleteAlarms, DeleteAnomalyDetector, DeleteDashboards, DeleteInsightRules,
            DeleteMetricDataQueryDefinition, DeleteMetricStream, DeleteResourceMetricsConfiguration,
            DisableAlarmActions, DisableInsightRules, DisassociateDatasetKmsKey, EnableAlarmActions,
            EnableInsightRules, PutAlarmMuteRule, PutAnomalyDetector, PutCompositeAlarm,
            PutDashboard, PutInsightRule, PutLogAlarm, PutManagedInsightRules, PutMetricAlarm,
            PutMetricData, PutMetricDataQueryDefinition, PutMetricStream, SetAlarmState,
            StartMetricStreams, StartOTelEnrichment, StopMetricStreams, StopOTelEnrichment,
            TagResource, UntagResource, UpdateOTelEnrichment, UpdateResourceMetricsConfiguration,
        ],
        Paid => [
            GetMetricData,
        ],
        ReferenceData => [
            ListManagedInsightRules,
        ],
        Secret => [
            GetMetricDataQueryDefinition,
        ],
    }
    defer {
        "DescribeAlarmsForMetric" => "Requires MetricName and Namespace with the complete Dimensions identity from ListMetrics, whose collection-valued identity is not expressible. Returns only standard single-metric alarms, not metric-math or composite alarms; use DescribeAlarms for complete alarm discovery.",
        "GetAlarmMuteRule" => "Requires AlarmMuteRuleName, but ListAlarmMuteRules.AlarmMuteRuleSummaries supplies AlarmMuteRuleArn and no name. Binding the complete ARN as a name is not documented; a reviewed ARN-resource extraction binding is missing.",
        "GetResourceMetricsConfiguration" => "Requires the external resource ResourceArn, but CloudWatch exposes no resource-metrics-configuration list operation. Needs reviewed cross-service resource discovery and bindings, including ResourceNotFoundException absence semantics; current bindings name same-service operation items only.",
        "ListMetrics" => "Returns metric descriptors, not values, but unique identity requires Namespace, MetricName and the entire unordered Dimensions list. Scalar identity paths cannot encode that identity without collisions. Linked-account results also require joining Metrics with the parallel OwningAccounts array; the default same-account listing still needs canonical dimension identity and omits metrics inactive for two weeks.",
        "ListTagsForResource" => "Tags have no resource ARN in the response. Correct ownership requires request/parent identity inheritance and fanout across alarm, dashboard, metric-stream and Contributor Insights rule parents; the current single-source binding and output-only identity cannot express that complete plan.",
    }
}
