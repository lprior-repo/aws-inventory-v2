use super::super::construction::{Input, Inventory};

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn(
        "ListFileSystems",
        "fileSystems",
        "fileSystemArn",
        Inventory::LOWER_NEXT_REGION,
    ),
    Inventory::key(
        "ListMountTargets",
        "mountTargets",
        &["mountTargetId"],
        Inventory::LOWER_NEXT_REGION,
    )
    .input(&[Input::Parent(
        "fileSystemId",
        "ListFileSystems",
        "fileSystemId",
    )]),
];
