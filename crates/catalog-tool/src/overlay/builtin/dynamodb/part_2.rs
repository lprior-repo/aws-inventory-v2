use super::super::lowering;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("DeleteTable", lowering::denied(DenyReason::Mutating)),
        (
            "DisableKinesisStreamingDestination",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "EnableKinesisStreamingDestination",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "ExportTableToPointInTime",
            lowering::denied(DenyReason::Mutating),
        ),
        ("ImportTable", lowering::denied(DenyReason::Mutating)),
        ("PutItem", lowering::denied(DenyReason::Mutating)),
        ("PutResourcePolicy", lowering::denied(DenyReason::Mutating)),
        (
            "RestoreTableFromBackup",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "RestoreTableToPointInTime",
            lowering::denied(DenyReason::Mutating),
        ),
        ("StartBulkPutItems", lowering::denied(DenyReason::Mutating)),
        ("TagResource", lowering::denied(DenyReason::Mutating)),
        ("TransactWriteItems", lowering::denied(DenyReason::Mutating)),
        ("UntagResource", lowering::denied(DenyReason::Mutating)),
        (
            "UpdateContinuousBackups",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "UpdateContributorInsights",
            lowering::denied(DenyReason::Mutating),
        ),
        ("UpdateGlobalTable", lowering::denied(DenyReason::Mutating)),
        (
            "UpdateGlobalTableSettings",
            lowering::denied(DenyReason::Mutating),
        ),
        ("UpdateItem", lowering::denied(DenyReason::Mutating)),
        (
            "UpdateKinesisStreamingDestination",
            lowering::denied(DenyReason::Mutating),
        ),
        ("UpdateTable", lowering::denied(DenyReason::Mutating)),
    ])
}
