use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "networkmonitor", &[
    inventory!(Region "ListMonitors", "monitors", Id::Arn("monitorArn"), LowerNext,
        &["monitorArn", "monitorName", "state"], tags: "tags"),
    Resource {
        bindings: &[("monitorName", "ListMonitors", "monitorName")],
        ..inventory!(Region "GetMonitor", "probes", Id::Arn("probeArn"), None,
            &["probeArn", "probeId", "sourceArn", "state"], tags: "tags")
    },
];
    deny(DenyReason::Mutating) => [
        CreateMonitor, CreateProbe, DeleteMonitor, DeleteProbe, TagResource, UntagResource,
        UpdateMonitor, UpdateProbe,
    ],
    context("monitorName, probeId") => [GetProbe],
    context("resourceArn") => [ListTagsForResource],
}
