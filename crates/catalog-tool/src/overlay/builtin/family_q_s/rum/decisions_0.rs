use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[(
        "GetAppMonitor",
        "Required selectors Name are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members AppMonitor. Pinned purpose: Retrieves the complete configuration information for one app monitor.",
    )],
    denied: &[(
        DenyReason::Mutating,
        &[
            "BatchCreateRumMetricDefinitions",
            "BatchDeleteRumMetricDefinitions",
            "CreateAppMonitor",
            "DeleteAppMonitor",
            "DeleteResourcePolicy",
            "DeleteRumMetricsDestination",
            "PutResourcePolicy",
            "PutRumEvents",
            "PutRumMetricsDestination",
            "TagResource",
            "UntagResource",
            "UpdateAppMonitor",
            "UpdateRumMetricDefinition",
        ],
    )],
};
