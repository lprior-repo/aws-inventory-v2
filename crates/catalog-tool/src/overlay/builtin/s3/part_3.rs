use super::super::lowering::denied;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DeleteBucketIntelligentTieringConfiguration",
            denied(DenyReason::Mutating),
        ),
        (
            "DeleteBucketInventoryConfiguration",
            denied(DenyReason::Mutating),
        ),
        ("DeleteBucketLifecycle", denied(DenyReason::Mutating)),
        (
            "DeleteBucketMetadataConfiguration",
            denied(DenyReason::Mutating),
        ),
        (
            "DeleteBucketMetadataTableConfiguration",
            denied(DenyReason::Mutating),
        ),
        (
            "DeleteBucketMetricsConfiguration",
            denied(DenyReason::Mutating),
        ),
        (
            "DeleteBucketOwnershipControls",
            denied(DenyReason::Mutating),
        ),
        ("DeleteBucketPolicy", denied(DenyReason::Mutating)),
        ("DeleteBucketReplication", denied(DenyReason::Mutating)),
        ("DeleteBucketTagging", denied(DenyReason::Mutating)),
        ("DeleteBucketWebsite", denied(DenyReason::Mutating)),
        ("DeleteObject", denied(DenyReason::Mutating)),
        ("DeleteObjectAnnotation", denied(DenyReason::Mutating)),
        ("DeleteObjectTagging", denied(DenyReason::Mutating)),
        ("DeleteObjects", denied(DenyReason::Mutating)),
        ("DeletePublicAccessBlock", denied(DenyReason::Mutating)),
        ("PutBucketAbac", denied(DenyReason::Mutating)),
        (
            "PutBucketAccelerateConfiguration",
            denied(DenyReason::Mutating),
        ),
        ("PutBucketAcl", denied(DenyReason::Mutating)),
        (
            "PutBucketAnalyticsConfiguration",
            denied(DenyReason::Mutating),
        ),
    ])
}
