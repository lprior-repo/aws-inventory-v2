use super::super::lowering::{cursor, operations, plan};
use super::super::path;
use crate::overlay::{FixedValue, Identity, NameError, OperationOverlay, RequestRouting};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "ListBuckets" => plan!(
            Enumerate Account "Buckets", Identity::Template("arn:{partition}:s3:::{Name}".to_owned()), cursor("ContinuationToken", "ContinuationToken")?,
            routing: RequestRouting::S3,
            queryable: vec![path("Name")?, path("BucketRegion")?, path("CreationDate")?],
            fixed: [(path("MaxBuckets")?, FixedValue::Integer(10000))]
                    .into_iter()
                    .collect()),
    })
}
