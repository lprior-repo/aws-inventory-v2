use super::super::lowering::denied;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("GetMetricStatistics", denied(DenyReason::Content)),
        ("GetMetricWidgetImage", denied(DenyReason::Content)),
        ("GetMetricData", denied(DenyReason::Paid)),
        ("ListManagedInsightRules", denied(DenyReason::ReferenceData)),
        ("AssociateDatasetKmsKey", denied(DenyReason::Mutating)),
        (
            "CreateResourceMetricsConfiguration",
            denied(DenyReason::Mutating),
        ),
        ("DeleteAlarmMuteRule", denied(DenyReason::Mutating)),
        ("DeleteAlarms", denied(DenyReason::Mutating)),
        ("DeleteAnomalyDetector", denied(DenyReason::Mutating)),
        ("DeleteDashboards", denied(DenyReason::Mutating)),
        ("DeleteInsightRules", denied(DenyReason::Mutating)),
        (
            "DeleteMetricDataQueryDefinition",
            denied(DenyReason::Mutating),
        ),
        ("DeleteMetricStream", denied(DenyReason::Mutating)),
        (
            "DeleteResourceMetricsConfiguration",
            denied(DenyReason::Mutating),
        ),
        ("DisableAlarmActions", denied(DenyReason::Mutating)),
        ("DisableInsightRules", denied(DenyReason::Mutating)),
        ("DisassociateDatasetKmsKey", denied(DenyReason::Mutating)),
        ("EnableAlarmActions", denied(DenyReason::Mutating)),
        ("EnableInsightRules", denied(DenyReason::Mutating)),
        ("PutAlarmMuteRule", denied(DenyReason::Mutating)),
    ])
}
