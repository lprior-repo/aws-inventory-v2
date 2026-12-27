use super::super::name;
use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        ConfigureLogs, CreateChannel, CreateHarvestJob, CreateOriginEndpoint, DeleteChannel,
        DeleteOriginEndpoint, RotateChannelCredentials, RotateIngestEndpointCredentials,
        TagResource, UntagResource, UpdateChannel, UpdateOriginEndpoint,
    ],
    deny(DenyReason::Secret) => [DescribeChannel, ListChannels],
    context("Id") => [DescribeHarvestJob, DescribeOriginEndpoint],
    summary => [ListHarvestJobs],
    context("ResourceArn") => [ListTagsForResource],
};

const LIST_ORIGIN_ENDPOINTS: &str = "ListOriginEndpoints";

const RESOURCES: &[Resource] = &[
    inventory!(Region LIST_ORIGIN_ENDPOINTS, "OriginEndpoints", Id::Arn("Arn"), Next,
    &["Arn", "ChannelId", "Id", "ManifestName"], tags: "Tags"),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let mut overlay = compile("mediapackage", GROUPS, RESOURCES)?;
    let plan = overlay
        .operations
        .get_mut(&name(LIST_ORIGIN_ENDPOINTS)?)
        .ok_or_else(|| NameError {
            value: LIST_ORIGIN_ENDPOINTS.to_owned(),
        })?;
    plan.page_size = Some(50);
    Ok(overlay)
}
