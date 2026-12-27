use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "pcs", &[
    inventory!(Region "ListClusters", "clusters", Id::Arn("arn"), LowerNext,
        &["arn", "name", "id", "status"]),
    inventory!(Region "ListComputeNodeGroups", "computeNodeGroups", Id::Arn("arn"), LowerNext,
        &["arn", "name", "id", "clusterId", "status"],
        bindings: &[("clusterIdentifier", "ListClusters", "id")]),
    inventory!(Region "ListQueues", "queues", Id::Arn("arn"), LowerNext,
        &["arn", "name", "id", "clusterId", "status"],
        bindings: &[("clusterIdentifier", "ListClusters", "id")]),
];
    deny(DenyReason::Mutating) => [
        CreateCluster, CreateComputeNodeGroup, CreateQueue, DeleteCluster, DeleteComputeNodeGroup,
        DeleteQueue, RegisterComputeNodeGroupInstance, TagResource, UntagResource, UpdateCluster,
        UpdateComputeNodeGroup, UpdateQueue,
    ],
    context("clusterIdentifier") => [GetCluster],
    context("clusterIdentifier, computeNodeGroupIdentifier") => [GetComputeNodeGroup],
    context("clusterIdentifier, queueIdentifier") => [GetQueue],
    context("resourceArn") => [ListTagsForResource],
}
