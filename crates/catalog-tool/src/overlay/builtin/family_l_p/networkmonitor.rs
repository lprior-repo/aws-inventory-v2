use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreateMonitor,
            CreateProbe,
            DeleteMonitor,
            DeleteProbe,
            TagResource,
            UntagResource,
            UpdateMonitor,
            UpdateProbe
        ],
        DenyReason::Mutating,
    ),
    Group::context(ops![GetProbe], "monitorName, probeId"),
    Group::context(ops![ListTagsForResource], "resourceArn"),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListMonitors",
        "monitors",
        Id::Arn("monitorArn"),
        Some(("nextToken", "nextToken")),
        &["monitorArn", "monitorName", "state"],
        Some("tags"),
    ),
    Resource {
        bindings: &[("monitorName", "ListMonitors", "monitorName")],
        ..Resource::regional_inventory(
            "GetMonitor",
            "probes",
            Id::Arn("probeArn"),
            None,
            &["probeArn", "probeId", "sourceArn", "state"],
            Some("tags"),
        )
    },
];

define_overlay!("networkmonitor", GROUPS, RESOURCES);
