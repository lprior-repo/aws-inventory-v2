use super::support::{inventory_rows, karn, kkey, next_token, reviewed_with_model_deferrals};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "dax",
        inventory_rows! {
            "DescribeClusters" => listed("Clusters", karn("ClusterArn"), next_token(),
                &["ClusterArn", "IamRoleArn", "ClusterName", "NodeType", "Status", "ClusterEndpointEncryptionType", "NetworkType"]),
            "DescribeParameterGroups" => listed("ParameterGroups", kkey(&["ParameterGroupName"]),
                next_token(), &["ParameterGroupName"]),
            "DescribeSubnetGroups" => listed("SubnetGroups", kkey(&["SubnetGroupName"]),
                next_token(), &["SubnetGroupName", "VpcId"]),
        }?,
        &[super::s_dax_decisions_0::ENTRIES],
        &[],
        MODEL_DEFERRALS,
    )
}

super::super::lowering::model_deferrals! { pub(super),
    CreateCluster, CreateParameterGroup, CreateSubnetGroup, DecreaseReplicationFactor,
    DeleteCluster, DeleteParameterGroup, DeleteSubnetGroup, IncreaseReplicationFactor, ListTags,
    RebootNode, TagResource, UntagResource, UpdateCluster, UpdateParameterGroup, UpdateSubnetGroup,
}
