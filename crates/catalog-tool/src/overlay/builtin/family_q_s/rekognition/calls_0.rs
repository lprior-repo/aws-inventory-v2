use super::super::construction::{Input, Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListCollections",
        items: "CollectionIds",
        identity: ResourceIdentity::Key(&["$"]),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "DescribeProjects",
        items: "ProjectDescriptions",
        identity: ResourceIdentity::Arn("ProjectArn"),
        input: &[Input::Strings(
            "Features",
            &["CUSTOM_LABELS", "CONTENT_MODERATION"],
        )],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListStreamProcessors",
        items: "StreamProcessors",
        identity: ResourceIdentity::Key(&["Name"]),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListMediaAnalysisJobs",
        items: "MediaAnalysisJobs",
        identity: ResourceIdentity::Key(&["JobId"]),
        ..Inventory::NEXT_REGION
    },
];
