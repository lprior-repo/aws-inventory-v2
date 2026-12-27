use super::super::name;
use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "ConfigureLogs",
            "CreateChannel",
            "CreateHarvestJob",
            "CreateOriginEndpoint",
            "DeleteChannel",
            "DeleteOriginEndpoint",
            "RotateChannelCredentials",
            "RotateIngestEndpointCredentials",
            "TagResource",
            "UntagResource",
            "UpdateChannel",
            "UpdateOriginEndpoint",
        ],
        DenyReason::Mutating,
    ),
    Group::deny(&["DescribeChannel", "ListChannels"], DenyReason::Secret),
    Group::context(&["DescribeHarvestJob", "DescribeOriginEndpoint"], "Id"),
    Group::summary(&["ListHarvestJobs"]),
    Group::context(&["ListTagsForResource"], "ResourceArn"),
];

const LIST_ORIGIN_ENDPOINTS: &str = "ListOriginEndpoints";

const RESOURCES: &[Resource] = &[Resource::regional_inventory(
    LIST_ORIGIN_ENDPOINTS,
    "OriginEndpoints",
    Id::Arn("Arn"),
    Some(("NextToken", "NextToken")),
    &["Arn", "ChannelId", "Id", "ManifestName"],
    Some("Tags"),
)];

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
