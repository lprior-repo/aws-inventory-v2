use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[],
    denied: &[
        (DenyReason::Mutating, &["DeleteHumanLoop", "StopHumanLoop"]),
        (
            DenyReason::Content,
            &["DescribeHumanLoop", "ListHumanLoops"],
        ),
        (DenyReason::Paid, &["StartHumanLoop"]),
    ],
};
