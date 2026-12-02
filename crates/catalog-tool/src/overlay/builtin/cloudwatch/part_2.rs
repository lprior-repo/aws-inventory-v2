use super::super::lowering::denied;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("PutAnomalyDetector", denied(DenyReason::Mutating)),
        ("PutCompositeAlarm", denied(DenyReason::Mutating)),
        ("PutDashboard", denied(DenyReason::Mutating)),
        ("PutInsightRule", denied(DenyReason::Mutating)),
        ("PutLogAlarm", denied(DenyReason::Mutating)),
        ("PutManagedInsightRules", denied(DenyReason::Mutating)),
        ("PutMetricAlarm", denied(DenyReason::Mutating)),
        ("PutMetricData", denied(DenyReason::Mutating)),
        ("PutMetricDataQueryDefinition", denied(DenyReason::Mutating)),
        ("PutMetricStream", denied(DenyReason::Mutating)),
        ("SetAlarmState", denied(DenyReason::Mutating)),
        ("StartMetricStreams", denied(DenyReason::Mutating)),
        ("StartOTelEnrichment", denied(DenyReason::Mutating)),
        ("StopMetricStreams", denied(DenyReason::Mutating)),
        ("StopOTelEnrichment", denied(DenyReason::Mutating)),
        ("TagResource", denied(DenyReason::Mutating)),
        ("UntagResource", denied(DenyReason::Mutating)),
        ("UpdateOTelEnrichment", denied(DenyReason::Mutating)),
        (
            "UpdateResourceMetricsConfiguration",
            denied(DenyReason::Mutating),
        ),
    ])
}
