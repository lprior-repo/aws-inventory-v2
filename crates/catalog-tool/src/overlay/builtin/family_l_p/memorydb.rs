use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        BatchUpdateCluster, CopySnapshot, CreateACL, CreateCluster, CreateMultiRegionCluster,
        CreateParameterGroup, CreateSnapshot, CreateSubnetGroup, CreateUser, DeleteACL,
        DeleteCluster, DeleteMultiRegionCluster, DeleteParameterGroup, DeleteSnapshot,
        DeleteSubnetGroup, DeleteUser, FailoverShard, PurchaseReservedNodesOffering,
        ResetParameterGroup, TagResource, UntagResource, UpdateACL, UpdateCluster,
        UpdateMultiRegionCluster, UpdateParameterGroup, UpdateSubnetGroup, UpdateUser,
    ],
    summary => [
        DescribeEngineVersions, DescribeEvents, DescribeMultiRegionParameterGroups,
        DescribeReservedNodes, DescribeReservedNodesOfferings, DescribeServiceUpdates,
    ],
    context("MultiRegionParameterGroupName") => [DescribeMultiRegionParameters],
    context("ParameterGroupName") => [DescribeParameters],
    context("MultiRegionClusterName") => [ListAllowedMultiRegionClusterUpdates],
    context("ClusterName") => [ListAllowedNodeTypeUpdates],
    context("ResourceArn") => [ListTags],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "DescribeClusters", "Clusters", Id::Arn("ARN"), Next,
    &[
        "ARN", "Name", "Status", "MultiRegionClusterName", "NodeType", "ParameterGroupName",
        "ParameterGroupStatus", "SubnetGroupName", "KmsKeyId", "SnsTopicArn", "SnsTopicStatus",
        "ACLName", "NetworkType",
    ]),
    inventory!(Region "DescribeMultiRegionClusters", "MultiRegionClusters", Id::Arn("ARN"), Next,
        &["ARN", "MultiRegionClusterName", "Status", "NodeType", "MultiRegionParameterGroupName"]),
    inventory!(Region "DescribeParameterGroups", "ParameterGroups", Id::Arn("ARN"), Next,
        &["ARN", "Name"]),
    inventory!(Region "DescribeSubnetGroups", "SubnetGroups", Id::Arn("ARN"), Next,
        &["ARN", "Name", "VpcId"]),
    inventory!(Region "DescribeACLs", "ACLs", Id::Arn("ARN"), Next, &["ARN", "Name", "Status"]),
    inventory!(Region "DescribeUsers", "Users", Id::Arn("ARN"), Next, &["ARN", "Name", "Status"]),
    inventory!(Region "DescribeSnapshots", "Snapshots", Id::Arn("ARN"), Next,
        &["ARN", "Name", "Status", "KmsKeyId"]),
];

define_overlay!("memorydb", GROUPS, RESOURCES);
