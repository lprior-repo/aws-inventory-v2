use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CancelHarvestJob,
            CreateChannel,
            CreateChannelGroup,
            CreateHarvestJob,
            CreateOriginEndpoint,
            DeleteChannel,
            DeleteChannelGroup,
            DeleteChannelPolicy,
            DeleteOriginEndpoint,
            DeleteOriginEndpointPolicy,
            PutChannelPolicy,
            PutOriginEndpointPolicy,
            ResetChannelState,
            ResetOriginEndpointState,
            TagResource,
            UntagResource,
            UpdateChannel,
            UpdateChannelGroup,
            UpdateOriginEndpoint
        ],
        DenyReason::Mutating,
    ),
    Group::context(
        ops![GetChannel, GetChannelPolicy],
        "ChannelGroupName, ChannelName",
    ),
    Group::context(ops![GetChannelGroup, ListHarvestJobs], "ChannelGroupName"),
    Group::context(
        ops![GetHarvestJob],
        "ChannelGroupName, ChannelName, OriginEndpointName, HarvestJobName",
    ),
    Group::context(
        ops![GetOriginEndpoint, GetOriginEndpointPolicy],
        "ChannelGroupName, ChannelName, OriginEndpointName",
    ),
    Group::context(ops![ListTagsForResource], "ResourceArn"),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListChannelGroups",
        "Items",
        Id::Arn("Arn"),
        Some(("NextToken", "NextToken")),
        &["Arn", "ChannelGroupName"],
        None,
    ),
    Resource {
        bindings: &[("ChannelGroupName", "ListChannelGroups", "ChannelGroupName")],
        ..Resource::regional_inventory(
            "ListChannels",
            "Items",
            Id::Arn("Arn"),
            Some(("NextToken", "NextToken")),
            &["Arn", "ChannelName", "ChannelGroupName", "InputType"],
            None,
        )
    },
    Resource {
        bindings: &[
            ("ChannelGroupName", "ListChannels", "ChannelGroupName"),
            ("ChannelName", "ListChannels", "ChannelName"),
        ],
        ..Resource::regional_inventory(
            "ListOriginEndpoints",
            "Items",
            Id::Arn("Arn"),
            Some(("NextToken", "NextToken")),
            &[
                "Arn",
                "ChannelGroupName",
                "ChannelName",
                "OriginEndpointName",
                "ContainerType",
            ],
            None,
        )
    },
];

define_overlay!("mediapackagev2", GROUPS, RESOURCES);
