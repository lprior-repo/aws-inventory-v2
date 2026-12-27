use super::super::construction::{Inventory, arn};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListEndpoints", "Endpoints", "EndpointArn"),
    arn("ListOutpostsWithS3", "Outposts", "S3OutpostArn"),
];
