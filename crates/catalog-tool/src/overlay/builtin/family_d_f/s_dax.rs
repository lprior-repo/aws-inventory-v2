use super::support::{inventory_rows, karn, kkey, reviewed_with_model_deferrals, tok2};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "dax",
        inventory_rows! {
            "DescribeClusters" => listed("Clusters", karn("ClusterArn"), tok2("NextToken", "NextToken"),
                &["ClusterArn", "IamRoleArn", "ClusterName", "NodeType", "Status", "ClusterEndpointEncryptionType", "NetworkType"]),
            "DescribeParameterGroups" => listed("ParameterGroups", kkey(&["ParameterGroupName"]),
                tok2("NextToken", "NextToken"), &["ParameterGroupName"]),
            "DescribeSubnetGroups" => listed("SubnetGroups", kkey(&["SubnetGroupName"]),
                tok2("NextToken", "NextToken"), &["SubnetGroupName", "VpcId"]),
        }?,
        &[super::s_dax_decisions_0::ENTRIES],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
super::super::lowering::model_deferrals! { pub(super),
    CreateCluster, CreateParameterGroup, CreateSubnetGroup, DecreaseReplicationFactor,
    DeleteCluster, DeleteParameterGroup, DeleteSubnetGroup, IncreaseReplicationFactor, ListTags,
    RebootNode, TagResource, UntagResource, UpdateCluster, UpdateParameterGroup, UpdateSubnetGroup,
}
