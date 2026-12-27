use super::super::construction::{Input, Inventory};

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn(
        "ListVectorBuckets",
        "vectorBuckets",
        "vectorBucketArn",
        Inventory::LOWER_NEXT_REGION,
    ),
    Inventory::arn(
        "ListIndexes",
        "indexes",
        "indexArn",
        Inventory::LOWER_NEXT_REGION,
    )
    .input(&[Input::Parent(
        "vectorBucketArn",
        "ListVectorBuckets",
        "vectorBucketArn",
    )]),
];
