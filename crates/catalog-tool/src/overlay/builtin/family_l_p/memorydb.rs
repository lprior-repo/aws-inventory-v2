use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            BatchUpdateCluster,
            CopySnapshot,
            CreateACL,
            CreateCluster,
            CreateMultiRegionCluster,
            CreateParameterGroup,
            CreateSnapshot,
            CreateSubnetGroup,
            CreateUser,
            DeleteACL,
            DeleteCluster,
            DeleteMultiRegionCluster,
            DeleteParameterGroup,
            DeleteSnapshot,
            DeleteSubnetGroup,
            DeleteUser,
            FailoverShard,
            PurchaseReservedNodesOffering,
            ResetParameterGroup,
            TagResource,
            UntagResource,
            UpdateACL,
            UpdateCluster,
            UpdateMultiRegionCluster,
            UpdateParameterGroup,
            UpdateSubnetGroup,
            UpdateUser
        ],
        DenyReason::Mutating,
    ),
    Group::summary(ops![
        DescribeEngineVersions,
        DescribeEvents,
        DescribeMultiRegionParameterGroups,
        DescribeReservedNodes,
        DescribeReservedNodesOfferings,
        DescribeServiceUpdates
    ]),
    Group::context(
        ops![DescribeMultiRegionParameters],
        "MultiRegionParameterGroupName",
    ),
    Group::context(ops![DescribeParameters], "ParameterGroupName"),
    Group::context(
        ops![ListAllowedMultiRegionClusterUpdates],
        "MultiRegionClusterName",
    ),
    Group::context(ops![ListAllowedNodeTypeUpdates], "ClusterName"),
    Group::context(ops![ListTags], "ResourceArn"),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "DescribeClusters",
        "Clusters",
        Id::Arn("ARN"),
        Some(("NextToken", "NextToken")),
        &[
            "ARN",
            "Name",
            "Status",
            "MultiRegionClusterName",
            "NodeType",
            "ParameterGroupName",
            "ParameterGroupStatus",
            "SubnetGroupName",
            "KmsKeyId",
            "SnsTopicArn",
            "SnsTopicStatus",
            "ACLName",
            "NetworkType",
        ],
        None,
    ),
    Resource::regional_inventory(
        "DescribeMultiRegionClusters",
        "MultiRegionClusters",
        Id::Arn("ARN"),
        Some(("NextToken", "NextToken")),
        &[
            "ARN",
            "MultiRegionClusterName",
            "Status",
            "NodeType",
            "MultiRegionParameterGroupName",
        ],
        None,
    ),
    Resource::regional_inventory(
        "DescribeParameterGroups",
        "ParameterGroups",
        Id::Arn("ARN"),
        Some(("NextToken", "NextToken")),
        &["ARN", "Name"],
        None,
    ),
    Resource::regional_inventory(
        "DescribeSubnetGroups",
        "SubnetGroups",
        Id::Arn("ARN"),
        Some(("NextToken", "NextToken")),
        &["ARN", "Name", "VpcId"],
        None,
    ),
    Resource::regional_inventory(
        "DescribeACLs",
        "ACLs",
        Id::Arn("ARN"),
        Some(("NextToken", "NextToken")),
        &["ARN", "Name", "Status"],
        None,
    ),
    Resource::regional_inventory(
        "DescribeUsers",
        "Users",
        Id::Arn("ARN"),
        Some(("NextToken", "NextToken")),
        &["ARN", "Name", "Status"],
        None,
    ),
    Resource::regional_inventory(
        "DescribeSnapshots",
        "Snapshots",
        Id::Arn("ARN"),
        Some(("NextToken", "NextToken")),
        &["ARN", "Name", "Status", "KmsKeyId"],
        None,
    ),
];

define_overlay!("memorydb", GROUPS, RESOURCES);
