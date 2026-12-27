use super::super::construction::{Inventory, key};

pub(super) const CALLS: &[Inventory] = &[
    key(
        "ListSlackChannelConfigurations",
        "slackChannelConfigurations",
        &["teamId", "channelId"],
    )
    .lower(),
    key(
        "ListSlackWorkspaceConfigurations",
        "slackWorkspaceConfigurations",
        &["teamId"],
    )
    .lower(),
];
