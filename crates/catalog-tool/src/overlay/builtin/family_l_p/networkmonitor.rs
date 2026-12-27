use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CreateMonitor, CreateProbe, DeleteMonitor, DeleteProbe, TagResource, UntagResource,
        UpdateMonitor, UpdateProbe,
    ],
    context("monitorName, probeId") => [GetProbe],
    context("resourceArn") => [ListTagsForResource],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListMonitors", "monitors", Id::Arn("monitorArn"), LowerNext,
        &["monitorArn", "monitorName", "state"], tags: "tags"),
    Resource {
        bindings: &[("monitorName", "ListMonitors", "monitorName")],
        ..inventory!(Region "GetMonitor", "probes", Id::Arn("probeArn"), None,
            &["probeArn", "probeId", "sourceArn", "state"], tags: "tags")
    },
];

define_overlay!("networkmonitor", GROUPS, RESOURCES);
