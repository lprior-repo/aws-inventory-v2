use super::support::{Review, inventory_rows, karn, kkey, next_token};

service_policy! {
    "dax", inventory_rows! {
        "DescribeClusters" => listed("Clusters", karn("ClusterArn"), next_token(),
            &["ClusterArn", "IamRoleArn", "ClusterName", "NodeType", "Status", "ClusterEndpointEncryptionType", "NetworkType"]),
        "DescribeParameterGroups" => listed("ParameterGroups", kkey(&["ParameterGroupName"]),
            next_token(), &["ParameterGroupName"]),
        "DescribeSubnetGroups" => listed("SubnetGroups", kkey(&["SubnetGroupName"]),
            next_token(), &["SubnetGroupName", "VpcId"]),
    }?;
    defer {
        DescribeDefaultParameters => Review::Summary("Returns the default system parameter information for the DAX caching software."),
        DescribeEvents => Review::Summary("Returns events related to DAX clusters and parameter groups."),
        DescribeParameters => Review::Custom("Parameters lacks ParameterGroupName; parameter names repeat across groups. Requires parent-input identity, not name-only identity.", "Returns the detailed parameter list for a particular parameter group."),
    }
    model: MODEL_DEFERRALS;
}

super::super::lowering::model_deferrals! { pub(super),
    CreateCluster, CreateParameterGroup, CreateSubnetGroup, DecreaseReplicationFactor,
    DeleteCluster, DeleteParameterGroup, DeleteSubnetGroup, IncreaseReplicationFactor, ListTags,
    RebootNode, TagResource, UntagResource, UpdateCluster, UpdateParameterGroup, UpdateSubnetGroup,
}
