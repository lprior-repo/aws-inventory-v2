use super::super::construction::{Input, Inventory, arn};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListVectorBuckets", "vectorBuckets", "vectorBucketArn").lower(),
    arn("ListIndexes", "indexes", "indexArn")
        .lower()
        .input(&[Input::Parent(
            "vectorBucketArn",
            "ListVectorBuckets",
            "vectorBucketArn",
        )]),
];
