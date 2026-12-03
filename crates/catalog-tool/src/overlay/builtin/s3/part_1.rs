use super::super::lowering::{deferred, denied};
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetBucketDefaultStorageClass",
            deferred(
                "Storage-class configuration enriches a bucket but requires owner-guarded ListBuckets binding, inherited bucket identity and regional dispatch; no complete safe binding is reviewed.",
            ),
        ),
        (
            "GetBucketRequestPayment",
            deferred(
                "Payer reports requester-pays configuration without consenting to charges. Requires Bucket=ListBuckets.Name, ExpectedBucketOwner=account, inherited bucket identity and regional addressing. Do not set RequestPayer=requester on any collector call.",
            ),
        ),
        (
            "GetBucketTagging",
            deferred(
                "TagSet.Key and TagSet.Value enrich the same bucket, not independent tag resources. Requires parent-identity inheritance, Bucket=ListBuckets.Name, ExpectedBucketOwner=account, regional addressing and NoSuchTagSet-to-empty-tag semantics. No tag payload is fabricated from ListBuckets.",
            ),
        ),
        (
            "GetBucketVersioning",
            deferred(
                "Status and MFADelete describe bucket versioning; neither identifies the bucket. Requires inherited parent identity, Bucket=ListBuckets.Name, ExpectedBucketOwner=account and regional addressing. An empty output denotes unversioned configuration, not a missing resource.",
            ),
        ),
        (
            "GetBucketWebsite",
            deferred(
                "RedirectAllRequestsTo, IndexDocument, ErrorDocument and RoutingRules are website configuration, never fetched objects or URLs. Requires inherited bucket identity, owner guard, regional addressing and missing-website handling. Do not follow redirect hosts or expand index/error document keys.",
            ),
        ),
        ("GetObject", denied(DenyReason::Content)),
        ("GetObjectAcl", denied(DenyReason::Content)),
        ("GetObjectAnnotation", denied(DenyReason::Content)),
        ("GetObjectAttributes", denied(DenyReason::Content)),
        ("GetObjectLegalHold", denied(DenyReason::Content)),
        (
            "GetObjectLockConfiguration",
            deferred(
                "ObjectLockConfiguration is bucket-level retention-default configuration despite the operation name; it is not GetObjectRetention. Requires Bucket=ListBuckets.Name, ExpectedBucketOwner=account, inherited bucket identity, regional addressing and missing-configuration handling.",
            ),
        ),
        ("GetObjectRetention", denied(DenyReason::Content)),
        ("GetObjectTagging", denied(DenyReason::Content)),
        ("GetObjectTorrent", denied(DenyReason::Content)),
        ("GetPart", denied(DenyReason::Content)),
        (
            "GetPublicAccessBlock",
            deferred(
                "PublicAccessBlockConfiguration contains bucket-level booleans, not effective account-wide public-access policy. Requires inherited bucket identity, owner guard, regional addressing and missing-configuration handling; account-level settings belong to a separately reviewed s3-control operation.",
            ),
        ),
        ("HeadBucket", denied(DenyReason::Mutating)),
        ("HeadObject", denied(DenyReason::Mutating)),
        (
            "ListBucketAnalyticsConfigurations",
            deferred(
                "AnalyticsConfigurationList.Id is unique only within a bucket. Requires parent Bucket+Id identity and Bucket=ListBuckets.Name, ExpectedBucketOwner=account plus per-bucket regional dispatch. Pagination is ContinuationToken -> NextContinuationToken with IsTruncated; items already contain the full configuration including StorageClassAnalysis.DataExport.Destination.S3BucketDestination.Bucket.",
            ),
        ),
        (
            "ListBucketIntelligentTieringConfigurations",
            deferred(
                "IntelligentTieringConfigurationList.Id is bucket-scoped configuration identity, not a global ID. Requires parent Bucket+Id identity, Bucket=ListBuckets.Name, ExpectedBucketOwner=account and regional dispatch. Pagination is ContinuationToken -> NextContinuationToken with IsTruncated; no object contents or tiering action is requested.",
            ),
        ),
        (
            "ListBucketInventoryConfigurations",
            deferred(
                "InventoryConfigurationList.Id requires parent Bucket+Id identity, owner guard and bucket-region/control endpoint dispatch. Pagination is ContinuationToken -> NextContinuationToken with IsTruncated. InventoryConfigurationList.Destination.S3BucketDestination.Bucket is a destination ARN; read only its configuration, never the exported inventory files.",
            ),
        ),
        (
            "ListBucketMetricsConfigurations",
            deferred(
                "MetricsConfigurationList.Id requires parent Bucket+Id identity, owner guard and bucket-region/control endpoint dispatch. Pagination is ContinuationToken -> NextContinuationToken with IsTruncated. Reads metric configuration only, never metric time series; list item parity must precede skipping GetBucketMetricsConfiguration.",
            ),
        ),
    ])
}
