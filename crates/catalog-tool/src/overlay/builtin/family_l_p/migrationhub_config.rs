use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![CreateHomeRegionControl, DeleteHomeRegionControl],
        DenyReason::Mutating,
    ),
    Group::summary(ops![GetHomeRegion]),
];

const RESOURCES: &[Resource] = &[Resource::home_region_inventory(
    "DescribeHomeRegionControls",
    "HomeRegionControls",
    Id::Key(&["ControlId"]),
    Some(("NextToken", "NextToken")),
    &["ControlId", "HomeRegion"],
    None,
)];

define_overlay!("migrationhub-config", GROUPS, RESOURCES);
