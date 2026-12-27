use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "migrationhub-config", &[
    inventory!(HomeRegion "DescribeHomeRegionControls", "HomeRegionControls", Id::Key(&["ControlId"]), Next,
    &["ControlId", "HomeRegion"]),
];
    deny(DenyReason::Mutating) => [CreateHomeRegionControl, DeleteHomeRegionControl],
    summary => [GetHomeRegion],
}
