use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CancelExportTask",
            "CancelImportTask",
            "CancelQuery",
            "CreateGraph",
            "CreateGraphSnapshot",
            "CreateGraphUsingImportTask",
            "CreatePrivateGraphEndpoint",
            "DeleteGraph",
            "DeleteGraphSnapshot",
            "DeletePrivateGraphEndpoint",
            "ResetGraph",
            "RestoreGraphFromSnapshot",
            "StartExportTask",
            "StartGraph",
            "StartImportTask",
            "StopGraph",
            "TagResource",
            "UntagResource",
            "UpdateGraph",
        ],
        DenyReason::Mutating,
    ),
    Group::deny(&["ExecuteQuery", "GetQuery"], DenyReason::Content),
    Group::context(&["GetExportTask", "GetImportTask"], "taskIdentifier"),
    Group::context(&["GetGraph", "GetGraphSummary"], "graphIdentifier"),
    Group::context(&["GetGraphSnapshot"], "snapshotIdentifier"),
    Group::context(&["GetPrivateGraphEndpoint"], "graphIdentifier, vpcId"),
    Group::summary(&["ListExportTasks", "ListImportTasks"]),
    Group::context(&["ListQueries"], "graphIdentifier, maxResults"),
    Group::context(&["ListTagsForResource"], "resourceArn"),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListGraphs",
        "graphs",
        Id::Arn("arn"),
        Some(("nextToken", "nextToken")),
        &["arn", "id", "name", "status"],
        None,
    ),
    Resource::regional_inventory(
        "ListGraphSnapshots",
        "graphSnapshots",
        Id::Arn("arn"),
        Some(("nextToken", "nextToken")),
        &["arn", "id", "name", "sourceGraphId", "status"],
        None,
    ),
    Resource {
        bindings: &[("graphIdentifier", "ListGraphs", "id")],
        ..Resource::regional_inventory(
            "ListPrivateGraphEndpoints",
            "privateGraphEndpoints",
            Id::Correlated(&["graphIdentifier"], &["vpcId"]),
            Some(("nextToken", "nextToken")),
            &["vpcId", "vpcEndpointId", "status"],
            None,
        )
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("neptune-graph", GROUPS, RESOURCES)
}
