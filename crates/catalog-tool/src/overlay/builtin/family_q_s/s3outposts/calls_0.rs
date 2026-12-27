use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListEndpoints",
        items: "Endpoints",
        identity: ResourceIdentity::Arn("EndpointArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListOutpostsWithS3",
        items: "Outposts",
        identity: ResourceIdentity::Arn("S3OutpostArn"),
        ..Inventory::NEXT_REGION
    },
];
