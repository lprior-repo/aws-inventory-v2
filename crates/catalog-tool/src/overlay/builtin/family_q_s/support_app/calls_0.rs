use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListSlackChannelConfigurations",
        items: "slackChannelConfigurations",
        identity: ResourceIdentity::Key(&["teamId", "channelId"]),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListSlackWorkspaceConfigurations",
        items: "slackWorkspaceConfigurations",
        identity: ResourceIdentity::Key(&["teamId"]),
        ..Inventory::LOWER_NEXT_REGION
    },
];
