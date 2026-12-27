use super::super::construction::{Input, Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListVectorBuckets",
        items: "vectorBuckets",
        identity: ResourceIdentity::Arn("vectorBucketArn"),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListIndexes",
        items: "indexes",
        identity: ResourceIdentity::Arn("indexArn"),
        input: &[Input::Parent(
            "vectorBucketArn",
            "ListVectorBuckets",
            "vectorBucketArn",
        )],
        ..Inventory::LOWER_NEXT_REGION
    },
];
