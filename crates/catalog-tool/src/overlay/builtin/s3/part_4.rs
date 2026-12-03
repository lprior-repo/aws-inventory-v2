use super::super::lowering::denied;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("PutBucketCors", denied(DenyReason::Mutating)),
        ("PutBucketEncryption", denied(DenyReason::Mutating)),
        (
            "PutBucketIntelligentTieringConfiguration",
            denied(DenyReason::Mutating),
        ),
        (
            "PutBucketInventoryConfiguration",
            denied(DenyReason::Mutating),
        ),
        (
            "PutBucketLifecycleConfiguration",
            denied(DenyReason::Mutating),
        ),
        ("PutBucketLogging", denied(DenyReason::Mutating)),
        (
            "PutBucketMetricsConfiguration",
            denied(DenyReason::Mutating),
        ),
        (
            "PutBucketNotificationConfiguration",
            denied(DenyReason::Mutating),
        ),
        ("PutBucketOwnershipControls", denied(DenyReason::Mutating)),
        ("PutBucketPolicy", denied(DenyReason::Mutating)),
        ("PutBucketReplication", denied(DenyReason::Mutating)),
        ("PutBucketRequestPayment", denied(DenyReason::Mutating)),
        ("PutBucketTagging", denied(DenyReason::Mutating)),
        ("PutBucketVersioning", denied(DenyReason::Mutating)),
        ("PutBucketWebsite", denied(DenyReason::Mutating)),
        ("PutObject", denied(DenyReason::Mutating)),
        ("PutObjectAcl", denied(DenyReason::Mutating)),
        ("PutObjectAnnotation", denied(DenyReason::Mutating)),
        ("PutObjectLegalHold", denied(DenyReason::Mutating)),
        ("PutObjectLockConfiguration", denied(DenyReason::Mutating)),
    ])
}
