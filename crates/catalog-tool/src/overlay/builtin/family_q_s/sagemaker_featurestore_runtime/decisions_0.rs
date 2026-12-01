use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[],
    denied: &[
        (DenyReason::Paid, &["BatchGetRecord", "GetRecord"]),
        (DenyReason::Content, &["BatchWriteRecord", "ListRecords"]),
        (
            DenyReason::Mutating,
            &["DeleteRecord", "PutRecord", "UpdateRecord"],
        ),
    ],
};
