use super::super::construction::{Input, Inventory, ResourceIdentity};
use crate::overlay::Scope;

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListFileSystems",
        items: "fileSystems",
        identity: ResourceIdentity::Arn("fileSystemArn"),
        token: Some(("nextToken", "nextToken")),
        scope: Scope::Region,
        input: &[],
        tags: None,
        queryable: &[],
    },
    Inventory {
        operation: "ListMountTargets",
        items: "mountTargets",
        identity: ResourceIdentity::Key(&["mountTargetId"]),
        token: Some(("nextToken", "nextToken")),
        scope: Scope::Region,
        input: &[Input::Parent(
            "fileSystemId",
            "ListFileSystems",
            "fileSystemId",
        )],
        tags: None,
        queryable: &[],
    },
];
