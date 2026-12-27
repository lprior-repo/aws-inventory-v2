use super::super::lowering::{cursor, operations, plan};
use super::super::path;
use crate::overlay::{
    Identity, IdentityChoice, IdentityLeaf, NameError, OperationOverlay, RequestRouting,
};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "ListDirectoryBuckets" => plan!(Enumerate Region "Buckets", Identity::Choice(IdentityChoice::PreferArn {
            path: path("BucketArn")?, fallback: IdentityLeaf::Key(vec![path("Name")?]),
            review: "ListDirectoryBuckets returns caller-owned regional directory buckets; BucketArn is optional and Name is the regional bucket identity. BucketRegion is not populated for this operation.".to_owned(),
        }), cursor("ContinuationToken", "ContinuationToken")?,
            routing: RequestRouting::S3ExpressControl,
            queryable: vec![path("Name")?, path("BucketArn")?]),
    })
}
