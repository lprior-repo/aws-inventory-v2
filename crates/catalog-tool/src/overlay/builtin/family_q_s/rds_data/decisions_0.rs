use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "CommitTransaction",
            "Required selectors resourceArn, secretArn, transactionId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members transactionStatus. Pinned purpose: Ends a SQL transaction started with the BeginTransaction operation and commits the changes.",
        ),
        (
            "RollbackTransaction",
            "Required selectors resourceArn, secretArn, transactionId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members transactionStatus. Pinned purpose: Performs a rollback of a transaction. Rolling back a transaction cancels its changes.",
        ),
    ],
    denied: &[
        (
            DenyReason::Paid,
            &["BatchExecuteStatement", "ExecuteSql", "ExecuteStatement"],
        ),
        (DenyReason::Mutating, &["BeginTransaction"]),
    ],
};
