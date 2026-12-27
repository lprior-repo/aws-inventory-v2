use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CancelHarvestJob",
            "CreateChannel",
            "CreateChannelGroup",
            "CreateHarvestJob",
            "CreateOriginEndpoint",
            "DeleteChannel",
            "DeleteChannelGroup",
            "DeleteChannelPolicy",
            "DeleteOriginEndpoint",
            "DeleteOriginEndpointPolicy",
            "PutChannelPolicy",
            "PutOriginEndpointPolicy",
            "ResetChannelState",
            "ResetOriginEndpointState",
            "TagResource",
            "UntagResource",
            "UpdateChannel",
            "UpdateChannelGroup",
            "UpdateOriginEndpoint",
        ],
        DenyReason::Mutating,
    ),
    Group::context(
        &["GetChannel", "GetChannelPolicy"],
        "ChannelGroupName, ChannelName",
    ),
    Group::context(&["GetChannelGroup", "ListHarvestJobs"], "ChannelGroupName"),
    Group::context(
        &["GetHarvestJob"],
        "ChannelGroupName, ChannelName, OriginEndpointName, HarvestJobName",
    ),
    Group::context(
        &["GetOriginEndpoint", "GetOriginEndpointPolicy"],
        "ChannelGroupName, ChannelName, OriginEndpointName",
    ),
    Group::context(&["ListTagsForResource"], "ResourceArn"),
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

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("mediapackagev2", GROUPS, RESOURCES)
}
