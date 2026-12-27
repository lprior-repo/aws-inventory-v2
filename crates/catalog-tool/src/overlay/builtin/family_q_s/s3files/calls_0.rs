use super::super::construction::{Input, Inventory, arn, key};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListFileSystems", "fileSystems", "fileSystemArn").lower(),
    key("ListMountTargets", "mountTargets", &["mountTargetId"])
        .lower()
        .input(&[Input::Parent(
            "fileSystemId",
            "ListFileSystems",
            "fileSystemId",
        )]),
];
