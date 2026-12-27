use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreateCluster,
            CreateComputeNodeGroup,
            CreateQueue,
            DeleteCluster,
            DeleteComputeNodeGroup,
            DeleteQueue,
            RegisterComputeNodeGroupInstance,
            TagResource,
            UntagResource,
            UpdateCluster,
            UpdateComputeNodeGroup,
            UpdateQueue
        ],
        DenyReason::Mutating,
    ),
    Group::context(ops![GetCluster], "clusterIdentifier"),
    Group::context(
        ops![GetComputeNodeGroup],
        "clusterIdentifier, computeNodeGroupIdentifier",
    ),
    Group::context(ops![GetQueue], "clusterIdentifier, queueIdentifier"),
    Group::context(ops![ListTagsForResource], "resourceArn"),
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

define_overlay!("pcs", GROUPS, RESOURCES);
