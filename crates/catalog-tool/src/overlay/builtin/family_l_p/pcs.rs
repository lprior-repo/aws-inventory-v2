use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CreateCluster, CreateComputeNodeGroup, CreateQueue, DeleteCluster, DeleteComputeNodeGroup,
        DeleteQueue, RegisterComputeNodeGroupInstance, TagResource, UntagResource, UpdateCluster,
        UpdateComputeNodeGroup, UpdateQueue,
    ],
    context("clusterIdentifier") => [GetCluster],
    context("clusterIdentifier, computeNodeGroupIdentifier") => [GetComputeNodeGroup],
    context("clusterIdentifier, queueIdentifier") => [GetQueue],
    context("resourceArn") => [ListTagsForResource],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListClusters", "clusters", Id::Arn("arn"), LowerNext,
        &["arn", "name", "id", "status"]),
    Resource {
        bindings: &[("clusterIdentifier", "ListClusters", "id")],
        ..inventory!(Region "ListComputeNodeGroups", "computeNodeGroups", Id::Arn("arn"), LowerNext,
            &["arn", "name", "id", "clusterId", "status"])
    },
    Resource {
        bindings: &[("clusterIdentifier", "ListClusters", "id")],
        ..inventory!(Region "ListQueues", "queues", Id::Arn("arn"), LowerNext,
            &["arn", "name", "id", "clusterId", "status"])
    },
];

define_overlay!("pcs", GROUPS, RESOURCES);
