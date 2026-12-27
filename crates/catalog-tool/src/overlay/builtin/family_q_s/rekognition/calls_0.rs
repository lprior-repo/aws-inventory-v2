use super::super::construction::{Input, Inventory, arn, key};

pub(super) const CALLS: &[Inventory] = &[
    key("ListCollections", "CollectionIds", &["$"]),
    arn("DescribeProjects", "ProjectDescriptions", "ProjectArn").input(&[Input::Strings(
        "Features",
        &["CUSTOM_LABELS", "CONTENT_MODERATION"],
    )]),
    key("ListStreamProcessors", "StreamProcessors", &["Name"]),
    key("ListMediaAnalysisJobs", "MediaAnalysisJobs", &["JobId"]),
];
