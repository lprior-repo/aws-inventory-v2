mod part_0;
use crate::overlay::{NameError, ServiceOverlay};

use super::lowering::{deferrals, reviewed};
use crate::classes::DenyReason;

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "cloudwatch",
        "2026-11-15",
        "Automated Sol model review",
        &[part_0::operations],
        &[
            (
                DenyReason::Content,
                &[
                    "DescribeAlarmContributors",
                    "DescribeAlarmHistory",
                    "GetInsightRuleReport",
                    "GetMetricStatistics",
                    "GetMetricWidgetImage",
                ],
            ),
            (
                DenyReason::Mutating,
                &[
                    "AssociateDatasetKmsKey",
                    "CreateResourceMetricsConfiguration",
                    "DeleteAlarmMuteRule",
                    "DeleteAlarms",
                    "DeleteAnomalyDetector",
                    "DeleteDashboards",
                    "DeleteInsightRules",
                    "DeleteMetricDataQueryDefinition",
                    "DeleteMetricStream",
                    "DeleteResourceMetricsConfiguration",
                    "DisableAlarmActions",
                    "DisableInsightRules",
                    "DisassociateDatasetKmsKey",
                    "EnableAlarmActions",
                    "EnableInsightRules",
                    "PutAlarmMuteRule",
                    "PutAnomalyDetector",
                    "PutCompositeAlarm",
                    "PutDashboard",
                    "PutInsightRule",
                    "PutLogAlarm",
                    "PutManagedInsightRules",
                    "PutMetricAlarm",
                    "PutMetricData",
                    "PutMetricDataQueryDefinition",
                    "PutMetricStream",
                    "SetAlarmState",
                    "StartMetricStreams",
                    "StartOTelEnrichment",
                    "StopMetricStreams",
                    "StopOTelEnrichment",
                    "TagResource",
                    "UntagResource",
                    "UpdateOTelEnrichment",
                    "UpdateResourceMetricsConfiguration",
                ],
            ),
            (DenyReason::Paid, &["GetMetricData"]),
            (DenyReason::ReferenceData, &["ListManagedInsightRules"]),
            (DenyReason::Secret, &["GetMetricDataQueryDefinition"]),
        ],
        deferrals! {
            "DescribeAlarmsForMetric" => "Requires MetricName and Namespace with the complete Dimensions identity from ListMetrics, whose collection-valued identity is not expressible. Returns only standard single-metric alarms, not metric-math or composite alarms; use DescribeAlarms for complete alarm discovery.",
            "GetAlarmMuteRule" => "Requires AlarmMuteRuleName, but ListAlarmMuteRules.AlarmMuteRuleSummaries supplies AlarmMuteRuleArn and no name. Binding the complete ARN as a name is not documented; a reviewed ARN-resource extraction binding is missing.",
            "GetResourceMetricsConfiguration" => "Requires the external resource ResourceArn, but CloudWatch exposes no resource-metrics-configuration list operation. Needs reviewed cross-service resource discovery and bindings, including ResourceNotFoundException absence semantics; current bindings name same-service operation items only.",
            "ListMetrics" => "Returns metric descriptors, not values, but unique identity requires Namespace, MetricName and the entire unordered Dimensions list. Scalar identity paths cannot encode that identity without collisions. Linked-account results also require joining Metrics with the parallel OwningAccounts array; the default same-account listing still needs canonical dimension identity and omits metrics inactive for two weeks.",
            "ListTagsForResource" => "Tags have no resource ARN in the response. Correct ownership requires request/parent identity inheritance and fanout across alarm, dashboard, metric-stream and Contributor Insights rule parents; the current single-source binding and output-only identity cannot express that complete plan.",
        },
    )
}
