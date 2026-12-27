use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &["CreateHomeRegionControl", "DeleteHomeRegionControl"],
        DenyReason::Mutating,
    ),
    Group::summary(&["GetHomeRegion"]),
];

const RESOURCES: &[Resource] = &[Resource::home_region_inventory(
    "DescribeHomeRegionControls",
    "HomeRegionControls",
    Id::Key(&["ControlId"]),
    Some(("NextToken", "NextToken")),
    &["ControlId", "HomeRegion"],
    None,
)];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("migrationhub-config", GROUPS, RESOURCES)
}
