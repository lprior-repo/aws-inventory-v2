use super::super::lowering::denied;
use super::super::{empty, path};
use crate::classes::DenyReason;
use crate::overlay::{
    Identity, IdentityChoice, IdentityLeaf, ItemSelector, NameError, OperationOverlay,
    OverlayClass, Paginator, RequestRouting, Scope, TokenPair,
};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
("ListDirectoryBuckets", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        routing: RequestRouting::S3ExpressControl,
        items: Some(ItemSelector::parse("Buckets")?),
        identity: Some(Identity::Choice(IdentityChoice::PreferArn {
            path: path("BucketArn")?, fallback: IdentityLeaf::Key(vec![path("Name")?]),
            review: "ListDirectoryBuckets returns caller-owned regional directory buckets; BucketArn is optional and Name is the regional bucket identity. BucketRegion is not populated for this operation.".to_owned(),
        })),
        queryable: vec![path("Name")?, path("BucketArn")?],
        paginator: Some(Paginator::Token(TokenPair { input: path("ContinuationToken")?, output: path("ContinuationToken")?, optional: false })),
        ..empty()
    }),
        ("ListMultipartUploads", denied(DenyReason::Content)),
        ("ListObjectAnnotations", denied(DenyReason::Content)),
        ("ListObjectVersions", denied(DenyReason::Content)),
        ("ListObjects", denied(DenyReason::Content)),
        ("ListObjectsV2", denied(DenyReason::Content)),
        ("ListParts", denied(DenyReason::Content)),
        ("SelectObjectContent", denied(DenyReason::Content)),
        ("AbortMultipartUpload", denied(DenyReason::Mutating)),
        ("CompleteMultipartUpload", denied(DenyReason::Mutating)),
        ("CopyObject", denied(DenyReason::Mutating)),
        ("CreateBucket", denied(DenyReason::Mutating)),
        ("CreateBucketMetadataConfiguration", denied(DenyReason::Mutating)),
        ("CreateBucketMetadataTableConfiguration", denied(DenyReason::Mutating)),
        ("CreateMultipartUpload", denied(DenyReason::Mutating)),
        ("CreateSession", denied(DenyReason::Secret)),
        ("DeleteBucket", denied(DenyReason::Mutating)),
        ("DeleteBucketAnalyticsConfiguration", denied(DenyReason::Mutating)),
        ("DeleteBucketCors", denied(DenyReason::Mutating)),
        ("DeleteBucketEncryption", denied(DenyReason::Mutating))
    ])
}
