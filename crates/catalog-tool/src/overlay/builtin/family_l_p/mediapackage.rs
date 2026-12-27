use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "mediapackage", &[
    inventory!(Region "ListOriginEndpoints", "OriginEndpoints", Id::Arn("Arn"), Next,
    &["Arn", "ChannelId", "Id", "ManifestName"], tags: "Tags", page: 50),
];
    deny(DenyReason::Mutating) => [
        ConfigureLogs, CreateChannel, CreateHarvestJob, CreateOriginEndpoint, DeleteChannel,
        DeleteOriginEndpoint, RotateChannelCredentials, RotateIngestEndpointCredentials,
        TagResource, UntagResource, UpdateChannel, UpdateOriginEndpoint,
    ],
    deny(DenyReason::Secret) => [DescribeChannel, ListChannels],
    context("Id") => [DescribeHarvestJob, DescribeOriginEndpoint],
    summary => [ListHarvestJobs],
    context("ResourceArn") => [ListTagsForResource],
}
