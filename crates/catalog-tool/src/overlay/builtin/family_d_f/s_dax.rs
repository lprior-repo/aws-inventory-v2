use super::support::{arn, inventory, key, queried, reviewed_with_model_deferrals, token};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "dax",
        vec![
            queried(
                inventory(
                    "DescribeClusters",
                    "Clusters",
                    arn("ClusterArn")?,
                    token("NextToken", "NextToken")?,
                )?,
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
                inventory(
                    "DescribeParameterGroups",
                    "ParameterGroups",
                    key(&["ParameterGroupName"])?,
                    token("NextToken", "NextToken")?,
                )?,
                &["ParameterGroupName"],
            )?,
            queried(
                inventory(
                    "DescribeSubnetGroups",
                    "SubnetGroups",
                    key(&["SubnetGroupName"])?,
                    token("NextToken", "NextToken")?,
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
