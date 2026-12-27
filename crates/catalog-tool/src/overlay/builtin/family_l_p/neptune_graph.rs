use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CancelExportTask,
            CancelImportTask,
            CancelQuery,
            CreateGraph,
            CreateGraphSnapshot,
            CreateGraphUsingImportTask,
            CreatePrivateGraphEndpoint,
            DeleteGraph,
            DeleteGraphSnapshot,
            DeletePrivateGraphEndpoint,
            ResetGraph,
            RestoreGraphFromSnapshot,
            StartExportTask,
            StartGraph,
            StartImportTask,
            StopGraph,
            TagResource,
            UntagResource,
            UpdateGraph
        ],
        DenyReason::Mutating,
    ),
    Group::deny(ops![ExecuteQuery, GetQuery], DenyReason::Content),
    Group::context(ops![GetExportTask, GetImportTask], "taskIdentifier"),
    Group::context(ops![GetGraph, GetGraphSummary], "graphIdentifier"),
    Group::context(ops![GetGraphSnapshot], "snapshotIdentifier"),
    Group::context(ops![GetPrivateGraphEndpoint], "graphIdentifier, vpcId"),
    Group::summary(ops![ListExportTasks, ListImportTasks]),
    Group::context(ops![ListQueries], "graphIdentifier, maxResults"),
    Group::context(ops![ListTagsForResource], "resourceArn"),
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

define_overlay!("neptune-graph", GROUPS, RESOURCES);
