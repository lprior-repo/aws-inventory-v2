use super::support::{entries, karn, kkey, op, reviewed_with_model_deferrals, tok2};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "dax",
        entries(&[
            op(
                "DescribeClusters",
                "Clusters",
                karn("ClusterArn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&[
                "ClusterArn",
                "IamRoleArn",
                "ClusterName",
                "NodeType",
                "Status",
                "ClusterEndpointEncryptionType",
                "NetworkType",
            ]),
            op(
                "DescribeParameterGroups",
                "ParameterGroups",
                kkey(&["ParameterGroupName"]),
                tok2("NextToken", "NextToken"),
            )
            .query(&["ParameterGroupName"]),
            op(
                "DescribeSubnetGroups",
                "SubnetGroups",
                kkey(&["SubnetGroupName"]),
                tok2("NextToken", "NextToken"),
            )
            .query(&["SubnetGroupName", "VpcId"]),
        ])?,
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
