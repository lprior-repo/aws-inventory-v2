use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[],
    denied: &[(
        DenyReason::Mutating,
        &[
            "AssociateLibraryItemReview",
            "AssociateQAppWithUser",
            "BatchCreateCategory",
            "BatchDeleteCategory",
            "BatchUpdateCategory",
            "CreateLibraryItem",
            "CreatePresignedUrl",
            "CreateQApp",
            "DeleteLibraryItem",
            "DeleteQApp",
            "DisassociateLibraryItemReview",
            "DisassociateQAppFromUser",
            "ExportQAppSessionData",
            "ImportDocument",
            "StartQAppSession",
            "StopQAppSession",
            "TagResource",
            "UntagResource",
            "UpdateLibraryItem",
            "UpdateLibraryItemMetadata",
            "UpdateQApp",
            "UpdateQAppPermissions",
            "UpdateQAppSession",
            "UpdateQAppSessionMetadata",
        ],
    )],
};
