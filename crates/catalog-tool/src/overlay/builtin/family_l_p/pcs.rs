use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CreateCluster",
            "CreateComputeNodeGroup",
            "CreateQueue",
            "DeleteCluster",
            "DeleteComputeNodeGroup",
            "DeleteQueue",
            "RegisterComputeNodeGroupInstance",
            "TagResource",
            "UntagResource",
            "UpdateCluster",
            "UpdateComputeNodeGroup",
            "UpdateQueue",
        ],
        DenyReason::Mutating,
    ),
    Group::context(&["GetCluster"], "clusterIdentifier"),
    Group::context(
        &["GetComputeNodeGroup"],
        "clusterIdentifier, computeNodeGroupIdentifier",
    ),
    Group::context(&["GetQueue"], "clusterIdentifier, queueIdentifier"),
    Group::context(&["ListTagsForResource"], "resourceArn"),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListClusters",
        "clusters",
        Id::Arn("arn"),
        Some(("nextToken", "nextToken")),
        &["arn", "name", "id", "status"],
        None,
    ),
    Resource {
        bindings: &[("clusterIdentifier", "ListClusters", "id")],
        ..Resource::regional_inventory(
            "ListComputeNodeGroups",
            "computeNodeGroups",
            Id::Arn("arn"),
            Some(("nextToken", "nextToken")),
            &["arn", "name", "id", "clusterId", "status"],
            None,
        )
    },
    Resource {
        bindings: &[("clusterIdentifier", "ListClusters", "id")],
        ..Resource::regional_inventory(
            "ListQueues",
            "queues",
            Id::Arn("arn"),
            Some(("nextToken", "nextToken")),
            &["arn", "name", "id", "clusterId", "status"],
            None,
        )
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("pcs", GROUPS, RESOURCES)
}
