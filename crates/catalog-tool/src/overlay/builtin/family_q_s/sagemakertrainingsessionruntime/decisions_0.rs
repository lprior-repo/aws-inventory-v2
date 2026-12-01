use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[],
    denied: &[(
        DenyReason::Mutating,
        &[
            "ExecuteSamplingOperation",
            "ExecuteTrainingOperation",
            "SampleTrainingSession",
        ],
    )],
};
