use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "mediatailor", &[
    inventory!(Region "ListChannels", "Items", Id::Arn("Arn"), Next,
        &["Arn", "ChannelName", "ChannelState"], tags: "Tags"),
    inventory!(Region "ListSourceLocations", "Items", Id::Arn("Arn"), Next,
        &["Arn", "SourceLocationName"], tags: "Tags"),
];
    deny(DenyReason::Mutating) => [
        ConfigureLogsForChannel, ConfigureLogsForPlaybackConfiguration, CreateChannel,
        CreateLiveSource, CreatePrefetchSchedule, CreateProgram, CreateSourceLocation,
        CreateVodSource, DeleteChannel, DeleteChannelPolicy, DeleteFunction, DeleteLiveSource,
        DeletePlaybackConfiguration, DeletePrefetchSchedule, DeleteProgram, DeleteSourceLocation,
        DeleteVodSource, PutChannelPolicy, PutFunction, PutPlaybackConfiguration, StartChannel,
        StopChannel, TagResource, UntagResource, UpdateChannel, UpdateLiveSource, UpdateProgram,
        UpdateSourceLocation, UpdateVodSource,
    ],
    context("ChannelName") => [DescribeChannel, GetChannelPolicy, GetChannelSchedule],
    context("LiveSourceName, SourceLocationName") => [DescribeLiveSource],
    context("ChannelName, ProgramName") => [DescribeProgram],
    context("SourceLocationName") => [DescribeSourceLocation, ListLiveSources, ListVodSources],
    context("SourceLocationName, VodSourceName") => [DescribeVodSource],
    context("FunctionId") => [GetFunction],
    context("Name") => [GetPlaybackConfiguration],
    context("Name, PlaybackConfigurationName") => [GetPrefetchSchedule],
    context("ResourceArn") => [ListAlerts, ListTagsForResource],
    summary => [ListFunctions, ListPlaybackConfigurations],
    context("PlaybackConfigurationName") => [ListPrefetchSchedules],
}
