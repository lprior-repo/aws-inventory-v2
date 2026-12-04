use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, OverlayClass, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group {
        operations: &[
            "BatchUpdateCluster",
            "CopySnapshot",
            "CreateACL",
            "CreateCluster",
            "CreateMultiRegionCluster",
            "CreateParameterGroup",
            "CreateSnapshot",
            "CreateSubnetGroup",
            "CreateUser",
            "DeleteACL",
            "DeleteCluster",
            "DeleteMultiRegionCluster",
            "DeleteParameterGroup",
            "DeleteSnapshot",
            "DeleteSubnetGroup",
            "DeleteUser",
            "FailoverShard",
            "PurchaseReservedNodesOffering",
            "ResetParameterGroup",
            "TagResource",
            "UntagResource",
            "UpdateACL",
            "UpdateCluster",
            "UpdateMultiRegionCluster",
            "UpdateParameterGroup",
            "UpdateSubnetGroup",
            "UpdateUser",
        ],
        class: OverlayClass::Deny(DenyReason::Mutating),
        reason: None,
    },
    Group {
        operations: &[
            "DescribeEngineVersions",
            "DescribeEvents",
            "DescribeMultiRegionParameterGroups",
            "DescribeReservedNodes",
            "DescribeReservedNodesOfferings",
            "DescribeServiceUpdates",
        ],
        class: OverlayClass::Defer,
        reason: Some(
            "The authorized metadata summaries are collected separately; this operation has no complete resource identity, safety and discovery contract.",
        ),
    },
    Group {
        operations: &["DescribeMultiRegionParameters"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (MultiRegionParameterGroupName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["DescribeParameters"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (ParameterGroupName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["ListAllowedMultiRegionClusterUpdates"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (MultiRegionClusterName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["ListAllowedNodeTypeUpdates"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (ClusterName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["ListTags"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (ResourceArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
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

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("memorydb", GROUPS, RESOURCES)
}
