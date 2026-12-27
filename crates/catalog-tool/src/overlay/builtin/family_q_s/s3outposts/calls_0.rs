use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn(
        "ListEndpoints",
        "Endpoints",
        "EndpointArn",
        Inventory::NEXT_REGION,
    ),
    Inventory::arn(
        "ListOutpostsWithS3",
        "Outposts",
        "S3OutpostArn",
        Inventory::NEXT_REGION,
    ),
];
