use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[],
    denied: &[
        (
            DenyReason::Paid,
            &["BatchExecuteStatement", "ExecuteSql", "ExecuteStatement"],
        ),
        (DenyReason::Mutating, &["BeginTransaction"]),
    ],
};
