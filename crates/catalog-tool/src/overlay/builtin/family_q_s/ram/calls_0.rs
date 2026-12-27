use super::super::construction::{Input, Inventory};

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn(
        "GetResourceShares",
        "resourceShares",
        "resourceShareArn",
        Inventory::LOWER_NEXT_REGION,
    )
    .input(&[Input::String("resourceOwner", "SELF")])
    .tags("tags"),
    Inventory::arn(
        "GetResourceShareInvitations",
        "resourceShareInvitations",
        "resourceShareInvitationArn",
        Inventory::LOWER_NEXT_REGION,
    ),
    Inventory::key(
        "ListPermissionAssociations",
        "permissions",
        &["resourceShareArn", "arn", "permissionVersion"],
        Inventory::LOWER_NEXT_REGION,
    )
    .input(&[Input::String("resourceOwner", "SELF")]),
    Inventory::key(
        "ListSourceAssociations",
        "sourceAssociations",
        &["resourceShareArn", "sourceId", "sourceType"],
        Inventory::LOWER_NEXT_REGION,
    ),
    Inventory::key(
        "ListReplacePermissionAssociationsWork",
        "replacePermissionAssociationsWorks",
        &["id"],
        Inventory::LOWER_NEXT_REGION,
    ),
];
