use super::policy::{Group, Id, Resource, compile};
use crate::overlay::Scope;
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
    Group::defer(
        &["GetExportTask", "GetImportTask"],
        "Expansion requires request context (taskIdentifier); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetGraph", "GetGraphSummary"],
        "Expansion requires request context (graphIdentifier); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetGraphSnapshot"],
        "Expansion requires request context (snapshotIdentifier); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetPrivateGraphEndpoint"],
        "Expansion requires request context (graphIdentifier, vpcId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListExportTasks", "ListImportTasks"],
        "The authorized metadata summaries are collected separately; this operation has no complete resource identity, safety and discovery contract.",
    ),
    Group::defer(
        &["ListQueries"],
        "Expansion requires request context (graphIdentifier, maxResults); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListTagsForResource"],
        "Expansion requires request context (resourceArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
];

const RESOURCES: &[Resource] = &[
    Resource {
        operation: "ListGraphs",
        items: "graphs",
        id: Id::Arn("arn"),
        scope: Scope::Region,
        tokens: Some(("nextToken", "nextToken")),
        query: &["arn", "id", "name", "status"],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "ListGraphSnapshots",
        items: "graphSnapshots",
        id: Id::Arn("arn"),
        scope: Scope::Region,
        tokens: Some(("nextToken", "nextToken")),
        query: &["arn", "id", "name", "sourceGraphId", "status"],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "ListPrivateGraphEndpoints",
        items: "privateGraphEndpoints",
        id: Id::Correlated(&["graphIdentifier"], &["vpcId"]),
        scope: Scope::Region,
        tokens: Some(("nextToken", "nextToken")),
        query: &["vpcId", "vpcEndpointId", "status"],
        tags: None,
        bindings: &[("graphIdentifier", "ListGraphs", "id")],
        fixed: &[],
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("neptune-graph", GROUPS, RESOURCES)
}
