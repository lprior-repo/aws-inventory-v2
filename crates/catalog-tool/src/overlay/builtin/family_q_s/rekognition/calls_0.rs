use super::super::construction::{Input, Inventory};

pub(super) const CALLS: &[Inventory] = &[
    Inventory::key(
        "ListCollections",
        "CollectionIds",
        &["$"],
        Inventory::NEXT_REGION,
    ),
    Inventory::arn(
        "DescribeProjects",
        "ProjectDescriptions",
        "ProjectArn",
        Inventory::NEXT_REGION,
    )
    .input(&[Input::Strings(
        "Features",
        &["CUSTOM_LABELS", "CONTENT_MODERATION"],
    )]),
    Inventory::key(
        "ListStreamProcessors",
        "StreamProcessors",
        &["Name"],
        Inventory::NEXT_REGION,
    ),
    Inventory::key(
        "ListMediaAnalysisJobs",
        "MediaAnalysisJobs",
        &["JobId"],
        Inventory::NEXT_REGION,
    ),
];
