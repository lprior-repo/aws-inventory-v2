use super::super::lowering;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("DescribeExport", lowering::denied(DenyReason::Content)),
        (
            "DescribeEndpoints",
            lowering::denied(DenyReason::ReferenceData),
        ),
        (
            "DescribeLimits",
            lowering::denied(DenyReason::ReferenceData),
        ),
        (
            "BatchExecuteStatement",
            lowering::denied(DenyReason::Content),
        ),
        ("BatchGetItem", lowering::denied(DenyReason::Content)),
        ("ExecuteStatement", lowering::denied(DenyReason::Content)),
        ("ExecuteTransaction", lowering::denied(DenyReason::Content)),
        ("GetItem", lowering::denied(DenyReason::Content)),
        ("Query", lowering::denied(DenyReason::Content)),
        ("Scan", lowering::denied(DenyReason::Content)),
        ("SearchVectors", lowering::denied(DenyReason::Content)),
        ("TransactGetItems", lowering::denied(DenyReason::Content)),
        ("BatchWriteItem", lowering::denied(DenyReason::Mutating)),
        (
            "CancelBulkOperation",
            lowering::denied(DenyReason::Mutating),
        ),
        ("CreateBackup", lowering::denied(DenyReason::Mutating)),
        ("CreateGlobalTable", lowering::denied(DenyReason::Mutating)),
        ("CreateTable", lowering::denied(DenyReason::Mutating)),
        ("DeleteBackup", lowering::denied(DenyReason::Mutating)),
        ("DeleteItem", lowering::denied(DenyReason::Mutating)),
        (
            "DeleteResourcePolicy",
            lowering::denied(DenyReason::Mutating),
        ),
    ])
}
