use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "neptune-graph", &[
    inventory!(Region "ListGraphs", "graphs", Id::Arn("arn"), LowerNext,
        &["arn", "id", "name", "status"]),
    inventory!(Region "ListGraphSnapshots", "graphSnapshots", Id::Arn("arn"), LowerNext,
        &["arn", "id", "name", "sourceGraphId", "status"]),
    Resource {
        bindings: &[("graphIdentifier", "ListGraphs", "id")],
        ..inventory!(Region "ListPrivateGraphEndpoints", "privateGraphEndpoints", Id::Correlated(&["graphIdentifier"], &["vpcId"]), LowerNext,
            &["vpcId", "vpcEndpointId", "status"])
    },
];
    deny(DenyReason::Mutating) => [
        CancelExportTask, CancelImportTask, CancelQuery, CreateGraph, CreateGraphSnapshot,
        CreateGraphUsingImportTask, CreatePrivateGraphEndpoint, DeleteGraph, DeleteGraphSnapshot,
        DeletePrivateGraphEndpoint, ResetGraph, RestoreGraphFromSnapshot, StartExportTask,
        StartGraph, StartImportTask, StopGraph, TagResource, UntagResource, UpdateGraph,
    ],
    deny(DenyReason::Content) => [ExecuteQuery, GetQuery],
    context("taskIdentifier") => [GetExportTask, GetImportTask],
    context("graphIdentifier") => [GetGraph, GetGraphSummary],
    context("snapshotIdentifier") => [GetGraphSnapshot],
    context("graphIdentifier, vpcId") => [GetPrivateGraphEndpoint],
    summary => [ListExportTasks, ListImportTasks],
    context("graphIdentifier, maxResults") => [ListQueries],
    context("resourceArn") => [ListTagsForResource],
}
