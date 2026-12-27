use super::super::construction::{Input, Inventory, arn, key};

pub(super) const CALLS: &[Inventory] = &[
    arn("GetResourceShares", "resourceShares", "resourceShareArn")
        .lower()
        .input(&[Input::String("resourceOwner", "SELF")])
        .tags("tags"),
    arn(
        "GetResourceShareInvitations",
        "resourceShareInvitations",
        "resourceShareInvitationArn",
    )
    .lower(),
    key(
        "ListPermissionAssociations",
        "permissions",
        &["resourceShareArn", "arn", "permissionVersion"],
    )
    .lower()
    .input(&[Input::String("resourceOwner", "SELF")]),
    key(
        "ListSourceAssociations",
        "sourceAssociations",
        &["resourceShareArn", "sourceId", "sourceType"],
    )
    .lower(),
    key(
        "ListReplacePermissionAssociationsWork",
        "replacePermissionAssociationsWorks",
        &["id"],
    )
    .lower(),
];
