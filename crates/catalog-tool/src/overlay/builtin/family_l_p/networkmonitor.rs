use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CreateMonitor",
            "CreateProbe",
            "DeleteMonitor",
            "DeleteProbe",
            "TagResource",
            "UntagResource",
            "UpdateMonitor",
            "UpdateProbe",
        ],
        DenyReason::Mutating,
    ),
    Group::context(&["GetProbe"], "monitorName, probeId"),
    Group::context(&["ListTagsForResource"], "resourceArn"),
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

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("networkmonitor", GROUPS, RESOURCES)
}
