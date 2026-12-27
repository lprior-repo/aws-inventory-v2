use super::support::{Review, corr, inventory_rows, karn, kkey, marker};

service_policy! {
    "emr", inventory_rows! {
        "ListClusters" => listed("Clusters", karn("ClusterArn"), marker(),
            &["ClusterArn", "Id", "Name"]),
        "ListSecurityConfigurations" => listed("SecurityConfigurations", kkey(&["Name"]),
            marker(), &["Name"]),
        "ListStudios" => listed("Studios", kkey(&["StudioId"]), marker(),
            &["StudioId", "Name", "VpcId"]),
        "ListNotebookExecutions" => listed("NotebookExecutions", kkey(&["NotebookExecutionId"]),
            marker(),
            &["NotebookExecutionId", "EditorId", "NotebookExecutionName", "Status"]).timestamp("From"),
        "ListStudioSessionMappings" => bound("SessionMappings",
            kkey(&["StudioId", "IdentityType", "IdentityId"]), marker(),
            &[("StudioId", "ListStudios", "StudioId")],
            &["StudioId", "IdentityType", "IdentityId", "SessionPolicyArn"]),
        "ListInstanceFleets" => bound("InstanceFleets", corr(&["ClusterId"], &["Id"]),
            marker(), &[("ClusterId", "ListClusters", "Id")],
            &["Id", "Name", "Status", "InstanceFleetType", "TargetOnDemandCapacity", "TargetSpotCapacity", "ProvisionedOnDemandCapacity", "ProvisionedSpotCapacity"]),
        "ListInstanceGroups" => bound("InstanceGroups", corr(&["ClusterId"], &["Id"]),
            marker(), &[("ClusterId", "ListClusters", "Id")],
            &["Id", "Name", "InstanceGroupType", "Market", "InstanceType", "RequestedInstanceCount", "RunningInstanceCount", "Status"]),
        "ListSteps" => bound("Steps", corr(&["ClusterId"], &["Id"]), marker(),
            &[("ClusterId", "ListClusters", "Id")], &["Id", "Name", "Status", "ActionOnFailure"]),
    }?;
    defer {
        DescribeJobFlows => Review::Summary("This API is no longer supported and will eventually be removed."),
        DescribeReleaseLabel => Review::Summary("Provides Amazon EMR release label details, such as the releases available the Region where the API request is run, and the available applications for a specific Amazon EMR release label."),
        GetBlockPublicAccessConfiguration => Review::Summary("Returns the Amazon EMR block public access configuration for your Amazon Web Services account in the current Region."),
        ListReleaseLabels => Review::Summary("Retrieves release labels of Amazon EMR services in the Region where the API is called."),
        ModifyInstanceGroups => Review::Summary("ModifyInstanceGroups modifies the number of nodes and configuration settings of an instance group."),
    }
    deny {
        ListSessions => Secret,
        GetSessionEndpoint => Secret,
    }
    model: MODEL_DEFERRALS;
}

super::super::lowering::model_deferrals! { pub(super),
    AddInstanceFleet, AddInstanceGroups, AddJobFlowSteps, AddTags, CancelSteps,
    CreatePersistentAppUI, CreateSecurityConfiguration, CreateStudio, CreateStudioSessionMapping,
    DeleteSecurityConfiguration, DeleteStudio, DeleteStudioSessionMapping, DescribeCluster,
    DescribeNotebookExecution, DescribePersistentAppUI, DescribeSecurityConfiguration, DescribeStep,
    DescribeStudio, GetAutoTerminationPolicy, GetClusterSessionCredentials, GetManagedScalingPolicy,
    GetOnClusterAppUIPresignedURL, GetPersistentAppUIPresignedURL, GetSession,
    GetStudioSessionMapping, GetSystemTablesConfiguration, ListBootstrapActions, ListInstances,
    ListSupportedInstanceTypes, ModifyCluster, ModifyInstanceFleet, PutAutoScalingPolicy,
    PutAutoTerminationPolicy, PutBlockPublicAccessConfiguration, PutManagedScalingPolicy,
    RemoveAutoScalingPolicy, RemoveAutoTerminationPolicy, RemoveManagedScalingPolicy, RemoveTags,
    RunJobFlow, SetKeepJobFlowAliveWhenNoSteps, SetTerminationProtection,
    SetUnhealthyNodeReplacement, SetVisibleToAllUsers, StartNotebookExecution, StartSession,
    StopNotebookExecution, TerminateJobFlows, TerminateSession, UpdateStudio,
    UpdateStudioSessionMapping,
}
