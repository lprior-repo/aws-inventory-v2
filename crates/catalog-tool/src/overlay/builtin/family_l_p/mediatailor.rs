use super::policy::{Group, Id, Resource, compile};
use crate::overlay::Scope;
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
    Group::defer(
        &["DescribeChannel", "GetChannelPolicy", "GetChannelSchedule"],
        "Expansion requires request context (ChannelName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeLiveSource"],
        "Expansion requires request context (LiveSourceName, SourceLocationName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeProgram"],
        "Expansion requires request context (ChannelName, ProgramName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &[
            "DescribeSourceLocation",
            "ListLiveSources",
            "ListVodSources",
        ],
        "Expansion requires request context (SourceLocationName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeVodSource"],
        "Expansion requires request context (SourceLocationName, VodSourceName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetFunction"],
        "Expansion requires request context (FunctionId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetPlaybackConfiguration"],
        "Expansion requires request context (Name); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetPrefetchSchedule"],
        "Expansion requires request context (Name, PlaybackConfigurationName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListAlerts", "ListTagsForResource"],
        "Expansion requires request context (ResourceArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListFunctions", "ListPlaybackConfigurations"],
        "The authorized metadata summaries are collected separately; this operation has no complete resource identity, safety and discovery contract.",
    ),
    Group::defer(
        &["ListPrefetchSchedules"],
        "Expansion requires request context (PlaybackConfigurationName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
];

const RESOURCES: &[Resource] = &[
    Resource {
        operation: "ListChannels",
        items: "Items",
        id: Id::Arn("Arn"),
        scope: Scope::Region,
        tokens: Some(("NextToken", "NextToken")),
        query: &["Arn", "ChannelName", "ChannelState"],
        tags: Some("Tags"),
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "ListSourceLocations",
        items: "Items",
        id: Id::Arn("Arn"),
        scope: Scope::Region,
        tokens: Some(("NextToken", "NextToken")),
        query: &["Arn", "SourceLocationName"],
        tags: Some("Tags"),
        bindings: &[],
        fixed: &[],
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("mediatailor", GROUPS, RESOURCES)
}
