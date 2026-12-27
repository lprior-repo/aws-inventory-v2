use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = &[
    Inventory::key(
        "ListSlackChannelConfigurations",
        "slackChannelConfigurations",
        &["teamId", "channelId"],
        Inventory::LOWER_NEXT_REGION,
    ),
    Inventory::key(
        "ListSlackWorkspaceConfigurations",
        "slackWorkspaceConfigurations",
        &["teamId"],
        Inventory::LOWER_NEXT_REGION,
    ),
];
