use super::super::lowering::{arn, cursor, from_binding, keys, operations, plan};
use super::super::path;
use crate::overlay::{
    FixedValue, Identity, ItemSelector, NameError, OperationOverlay, Paginator, ResourceEmission,
};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "DescribeAnomalyDetectors" => plan!(
            Enumerate Region "AnomalyDetectors", keys(&["AnomalyDetectorId"])?, cursor("NextToken", "NextToken")?,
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
    })
}
