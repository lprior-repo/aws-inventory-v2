use super::super::construction::{Input, Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "GetResourceShares",
        items: "resourceShares",
        identity: ResourceIdentity::Arn("resourceShareArn"),
        input: &[Input::String("resourceOwner", "SELF")],
        tags: Some("tags"),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "GetResourceShareInvitations",
        items: "resourceShareInvitations",
        identity: ResourceIdentity::Arn("resourceShareInvitationArn"),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListPermissionAssociations",
        items: "permissions",
        identity: ResourceIdentity::Key(&["resourceShareArn", "arn", "permissionVersion"]),
        input: &[Input::String("resourceOwner", "SELF")],
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListSourceAssociations",
        items: "sourceAssociations",
        identity: ResourceIdentity::Key(&["resourceShareArn", "sourceId", "sourceType"]),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListReplacePermissionAssociationsWork",
        items: "replacePermissionAssociationsWorks",
        identity: ResourceIdentity::Key(&["id"]),
        ..Inventory::LOWER_NEXT_REGION
    },
];
