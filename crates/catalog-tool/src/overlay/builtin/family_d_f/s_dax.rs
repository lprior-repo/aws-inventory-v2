use super::support::{arn_paged, key_paged, queried, reviewed_with_model_deferrals};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "dax",
        vec![
            queried(
                arn_paged("DescribeClusters", "Clusters", "ClusterArn", "NextToken")?,
                &[
                    "ClusterArn",
                    "IamRoleArn",
                    "ClusterName",
                    "NodeType",
                    "Status",
                    "ClusterEndpointEncryptionType",
                    "NetworkType",
                ],
            )?,
            queried(
                key_paged(
                    "DescribeParameterGroups",
                    "ParameterGroups",
                    &["ParameterGroupName"],
                    "NextToken",
                )?,
                &["ParameterGroupName"],
            )?,
            queried(
                key_paged(
                    "DescribeSubnetGroups",
                    "SubnetGroups",
                    &["SubnetGroupName"],
                    "NextToken",
                )?,
                &["SubnetGroupName", "VpcId"],
            )?,
        ],
        &[super::s_dax_decisions_0::ENTRIES],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "CreateCluster",
    "CreateParameterGroup",
    "CreateSubnetGroup",
    "DecreaseReplicationFactor",
    "DeleteCluster",
    "DeleteParameterGroup",
    "DeleteSubnetGroup",
    "IncreaseReplicationFactor",
    "ListTags",
    "RebootNode",
    "TagResource",
    "UntagResource",
    "UpdateCluster",
    "UpdateParameterGroup",
    "UpdateSubnetGroup",
];
