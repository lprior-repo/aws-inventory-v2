use super::support::{corr, inventory_rows, karn, kkey, reviewed_with_model_deferrals, tok2};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "emr",
        inventory_rows! {
            "ListClusters" => listed("Clusters", karn("ClusterArn"), tok2("Marker", "Marker"),
                &["ClusterArn", "Id", "Name"]),
            "ListSecurityConfigurations" => listed("SecurityConfigurations", kkey(&["Name"]),
                tok2("Marker", "Marker"), &["Name"]),
            "ListStudios" => listed("Studios", kkey(&["StudioId"]), tok2("Marker", "Marker"),
                &["StudioId", "Name", "VpcId"]),
            "ListNotebookExecutions" => listed("NotebookExecutions", kkey(&["NotebookExecutionId"]),
                tok2("Marker", "Marker"),
                &["NotebookExecutionId", "EditorId", "NotebookExecutionName", "Status"]).timestamp("From"),
            "ListStudioSessionMappings" => bound("SessionMappings",
                kkey(&["StudioId", "IdentityType", "IdentityId"]), tok2("Marker", "Marker"),
                &[("StudioId", "ListStudios", "StudioId")],
                &["StudioId", "IdentityType", "IdentityId", "SessionPolicyArn"]),
            "ListInstanceFleets" => bound("InstanceFleets", corr(&["ClusterId"], &["Id"]),
                tok2("Marker", "Marker"), &[("ClusterId", "ListClusters", "Id")],
                &["Id", "Name", "Status", "InstanceFleetType", "TargetOnDemandCapacity", "TargetSpotCapacity", "ProvisionedOnDemandCapacity", "ProvisionedSpotCapacity"]),
            "ListInstanceGroups" => bound("InstanceGroups", corr(&["ClusterId"], &["Id"]),
                tok2("Marker", "Marker"), &[("ClusterId", "ListClusters", "Id")],
                &["Id", "Name", "InstanceGroupType", "Market", "InstanceType", "RequestedInstanceCount", "RunningInstanceCount", "Status"]),
            "ListSteps" => bound("Steps", corr(&["ClusterId"], &["Id"]), tok2("Marker", "Marker"),
                &[("ClusterId", "ListClusters", "Id")], &["Id", "Name", "Status", "ActionOnFailure"]),
        }?,
        &[
            super::s_emr_decisions_0::ENTRIES,
            super::s_emr_decisions_1::ENTRIES,
        ],
        &[
            ("ListSessions", DenyReason::Secret),
            ("GetSessionEndpoint", DenyReason::Secret),
        ],
        MODEL_DEFERRALS,
    )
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
