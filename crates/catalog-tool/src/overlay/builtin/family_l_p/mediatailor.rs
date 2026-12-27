use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            ConfigureLogsForChannel,
            ConfigureLogsForPlaybackConfiguration,
            CreateChannel,
            CreateLiveSource,
            CreatePrefetchSchedule,
            CreateProgram,
            CreateSourceLocation,
            CreateVodSource,
            DeleteChannel,
            DeleteChannelPolicy,
            DeleteFunction,
            DeleteLiveSource,
            DeletePlaybackConfiguration,
            DeletePrefetchSchedule,
            DeleteProgram,
            DeleteSourceLocation,
            DeleteVodSource,
            PutChannelPolicy,
            PutFunction,
            PutPlaybackConfiguration,
            StartChannel,
            StopChannel,
            TagResource,
            UntagResource,
            UpdateChannel,
            UpdateLiveSource,
            UpdateProgram,
            UpdateSourceLocation,
            UpdateVodSource
        ],
        DenyReason::Mutating,
    ),
    Group::context(
        ops![DescribeChannel, GetChannelPolicy, GetChannelSchedule],
        "ChannelName",
    ),
    Group::context(
        ops![DescribeLiveSource],
        "LiveSourceName, SourceLocationName",
    ),
    Group::context(ops![DescribeProgram], "ChannelName, ProgramName"),
    Group::context(
        ops![DescribeSourceLocation, ListLiveSources, ListVodSources],
        "SourceLocationName",
    ),
    Group::context(ops![DescribeVodSource], "SourceLocationName, VodSourceName"),
    Group::context(ops![GetFunction], "FunctionId"),
    Group::context(ops![GetPlaybackConfiguration], "Name"),
    Group::context(ops![GetPrefetchSchedule], "Name, PlaybackConfigurationName"),
    Group::context(ops![ListAlerts, ListTagsForResource], "ResourceArn"),
    Group::summary(ops![ListFunctions, ListPlaybackConfigurations]),
    Group::context(ops![ListPrefetchSchedules], "PlaybackConfigurationName"),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListChannels",
        "Items",
        Id::Arn("Arn"),
        Some(("NextToken", "NextToken")),
        &["Arn", "ChannelName", "ChannelState"],
        Some("Tags"),
    ),
    Resource::regional_inventory(
        "ListSourceLocations",
        "Items",
        Id::Arn("Arn"),
        Some(("NextToken", "NextToken")),
        &["Arn", "SourceLocationName"],
        Some("Tags"),
    ),
];

define_overlay!("mediatailor", GROUPS, RESOURCES);
