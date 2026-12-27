use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "ConfigureLogsForChannel",
            "ConfigureLogsForPlaybackConfiguration",
            "CreateChannel",
            "CreateLiveSource",
            "CreatePrefetchSchedule",
            "CreateProgram",
            "CreateSourceLocation",
            "CreateVodSource",
            "DeleteChannel",
            "DeleteChannelPolicy",
            "DeleteFunction",
            "DeleteLiveSource",
            "DeletePlaybackConfiguration",
            "DeletePrefetchSchedule",
            "DeleteProgram",
            "DeleteSourceLocation",
            "DeleteVodSource",
            "PutChannelPolicy",
            "PutFunction",
            "PutPlaybackConfiguration",
            "StartChannel",
            "StopChannel",
            "TagResource",
            "UntagResource",
            "UpdateChannel",
            "UpdateLiveSource",
            "UpdateProgram",
            "UpdateSourceLocation",
            "UpdateVodSource",
        ],
        DenyReason::Mutating,
    ),
    Group::context(
        &["DescribeChannel", "GetChannelPolicy", "GetChannelSchedule"],
        "ChannelName",
    ),
    Group::context(
        &["DescribeLiveSource"],
        "LiveSourceName, SourceLocationName",
    ),
    Group::context(&["DescribeProgram"], "ChannelName, ProgramName"),
    Group::context(
        &[
            "DescribeSourceLocation",
            "ListLiveSources",
            "ListVodSources",
        ],
        "SourceLocationName",
    ),
    Group::context(&["DescribeVodSource"], "SourceLocationName, VodSourceName"),
    Group::context(&["GetFunction"], "FunctionId"),
    Group::context(&["GetPlaybackConfiguration"], "Name"),
    Group::context(&["GetPrefetchSchedule"], "Name, PlaybackConfigurationName"),
    Group::context(&["ListAlerts", "ListTagsForResource"], "ResourceArn"),
    Group::summary(&["ListFunctions", "ListPlaybackConfigurations"]),
    Group::context(&["ListPrefetchSchedules"], "PlaybackConfigurationName"),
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

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("mediatailor", GROUPS, RESOURCES)
}
