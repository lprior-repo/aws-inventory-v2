use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[],
    denied: &[(
        DenyReason::Mutating,
        &[
            "StartFailureModeAssessment",
            "StartTestRun",
            "StopTestRun",
            "TagResource",
            "UntagResource",
            "UpdateAssertion",
            "UpdateDependency",
            "UpdateFailureModeFinding",
            "UpdatePolicy",
            "UpdateService",
            "UpdateServiceFunction",
            "UpdateSystem",
            "UpdateTest",
            "UpdateUserJourney",
        ],
    )],
};
