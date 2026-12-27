use super::super::construction::{Input, Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListFileSystems",
        items: "fileSystems",
        identity: ResourceIdentity::Arn("fileSystemArn"),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListMountTargets",
        items: "mountTargets",
        identity: ResourceIdentity::Key(&["mountTargetId"]),
        input: &[Input::Parent(
            "fileSystemId",
            "ListFileSystems",
            "fileSystemId",
        )],
        ..Inventory::LOWER_NEXT_REGION
    },
];
