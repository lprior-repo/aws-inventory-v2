use super::super::lowering::denied;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("PutObjectRetention", denied(DenyReason::Mutating)),
        ("PutObjectTagging", denied(DenyReason::Mutating)),
        ("PutPublicAccessBlock", denied(DenyReason::Mutating)),
        ("RenameObject", denied(DenyReason::Mutating)),
        ("RestoreObject", denied(DenyReason::Mutating)),
        (
            "UpdateBucketMetadataAnnotationTableConfiguration",
            denied(DenyReason::Mutating),
        ),
        (
            "UpdateBucketMetadataInventoryTableConfiguration",
            denied(DenyReason::Mutating),
        ),
        (
            "UpdateBucketMetadataJournalTableConfiguration",
            denied(DenyReason::Mutating),
        ),
        ("UpdateObjectEncryption", denied(DenyReason::Mutating)),
        ("UploadPart", denied(DenyReason::Mutating)),
        ("UploadPartCopy", denied(DenyReason::Mutating)),
        ("WriteGetObjectResponse", denied(DenyReason::Mutating)),
    ])
}
