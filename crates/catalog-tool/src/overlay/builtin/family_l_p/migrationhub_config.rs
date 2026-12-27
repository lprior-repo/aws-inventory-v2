use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [CreateHomeRegionControl, DeleteHomeRegionControl],
    summary => [GetHomeRegion],
};

const RESOURCES: &[Resource] = &[
    inventory!(HomeRegion "DescribeHomeRegionControls", "HomeRegionControls", Id::Key(&["ControlId"]), Next,
    &["ControlId", "HomeRegion"]),
];

define_overlay!("migrationhub-config", GROUPS, RESOURCES);
