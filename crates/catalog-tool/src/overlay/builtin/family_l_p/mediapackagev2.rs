use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CancelHarvestJob, CreateChannel, CreateChannelGroup, CreateHarvestJob, CreateOriginEndpoint,
        DeleteChannel, DeleteChannelGroup, DeleteChannelPolicy, DeleteOriginEndpoint,
        DeleteOriginEndpointPolicy, PutChannelPolicy, PutOriginEndpointPolicy, ResetChannelState,
        ResetOriginEndpointState, TagResource, UntagResource, UpdateChannel, UpdateChannelGroup,
        UpdateOriginEndpoint,
    ],
    context("ChannelGroupName, ChannelName") => [GetChannel, GetChannelPolicy],
    context("ChannelGroupName") => [GetChannelGroup, ListHarvestJobs],
    context("ChannelGroupName, ChannelName, OriginEndpointName, HarvestJobName") => [GetHarvestJob],
    context("ChannelGroupName, ChannelName, OriginEndpointName") => [
        GetOriginEndpoint, GetOriginEndpointPolicy,
    ],
    context("ResourceArn") => [ListTagsForResource],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListChannelGroups", "Items", Id::Arn("Arn"), Next,
        &["Arn", "ChannelGroupName"]),
    Resource {
        bindings: &[("ChannelGroupName", "ListChannelGroups", "ChannelGroupName")],
        ..inventory!(Region "ListChannels", "Items", Id::Arn("Arn"), Next,
            &["Arn", "ChannelName", "ChannelGroupName", "InputType"])
    },
    Resource {
        bindings: &[
            ("ChannelGroupName", "ListChannels", "ChannelGroupName"),
            ("ChannelName", "ListChannels", "ChannelName"),
        ],
        ..inventory!(Region "ListOriginEndpoints", "Items", Id::Arn("Arn"), Next,
            &["Arn", "ChannelGroupName", "ChannelName", "OriginEndpointName", "ContainerType"])
    },
];

define_overlay!("mediapackagev2", GROUPS, RESOURCES);
