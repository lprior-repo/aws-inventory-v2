use super::support::{corr, entries, karn, kkey, op, reviewed_with_model_deferrals, tok2};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "emr",
        entries(&[
            op(
                "ListClusters",
                "Clusters",
                karn("ClusterArn"),
                tok2("Marker", "Marker"),
            )
            .query(&["ClusterArn", "Id", "Name"]),
            op(
                "ListSecurityConfigurations",
                "SecurityConfigurations",
                kkey(&["Name"]),
                tok2("Marker", "Marker"),
            )
            .query(&["Name"]),
            op(
                "ListStudios",
                "Studios",
                kkey(&["StudioId"]),
                tok2("Marker", "Marker"),
            )
            .query(&["StudioId", "Name", "VpcId"]),
            op(
                "ListNotebookExecutions",
                "NotebookExecutions",
                kkey(&["NotebookExecutionId"]),
                tok2("Marker", "Marker"),
            )
            .timestamp("From")
            .query(&[
                "NotebookExecutionId",
                "EditorId",
                "NotebookExecutionName",
                "Status",
            ]),
            op(
                "ListStudioSessionMappings",
                "SessionMappings",
                kkey(&["StudioId", "IdentityType", "IdentityId"]),
                tok2("Marker", "Marker"),
            )
            .bind(&[("StudioId", "ListStudios", "StudioId")])
            .query(&["StudioId", "IdentityType", "IdentityId", "SessionPolicyArn"]),
            op(
                "ListInstanceFleets",
                "InstanceFleets",
                corr(&["ClusterId"], &["Id"]),
                tok2("Marker", "Marker"),
            )
            .bind(&[("ClusterId", "ListClusters", "Id")])
            .query(&[
                "Id",
                "Name",
                "Status",
                "InstanceFleetType",
                "TargetOnDemandCapacity",
                "TargetSpotCapacity",
                "ProvisionedOnDemandCapacity",
                "ProvisionedSpotCapacity",
            ]),
            op(
                "ListInstanceGroups",
                "InstanceGroups",
                corr(&["ClusterId"], &["Id"]),
                tok2("Marker", "Marker"),
            )
            .bind(&[("ClusterId", "ListClusters", "Id")])
            .query(&[
                "Id",
                "Name",
                "InstanceGroupType",
                "Market",
                "InstanceType",
                "RequestedInstanceCount",
                "RunningInstanceCount",
                "Status",
            ]),
            op(
                "ListSteps",
                "Steps",
                corr(&["ClusterId"], &["Id"]),
                tok2("Marker", "Marker"),
            )
            .bind(&[("ClusterId", "ListClusters", "Id")])
            .query(&["Id", "Name", "Status", "ActionOnFailure"]),
        ])?,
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

pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AddInstanceFleet",
    "AddInstanceGroups",
    "AddJobFlowSteps",
    "AddTags",
    "CancelSteps",
    "CreatePersistentAppUI",
    "CreateSecurityConfiguration",
    "CreateStudio",
    "CreateStudioSessionMapping",
    "DeleteSecurityConfiguration",
    "DeleteStudio",
    "DeleteStudioSessionMapping",
    "DescribeCluster",
    "DescribeNotebookExecution",
    "DescribePersistentAppUI",
    "DescribeSecurityConfiguration",
    "DescribeStep",
    "DescribeStudio",
    "GetAutoTerminationPolicy",
    "GetClusterSessionCredentials",
    "GetManagedScalingPolicy",
    "GetOnClusterAppUIPresignedURL",
    "GetPersistentAppUIPresignedURL",
    "GetSession",
    "GetStudioSessionMapping",
    "GetSystemTablesConfiguration",
    "ListBootstrapActions",
    "ListInstances",
    "ListSupportedInstanceTypes",
    "ModifyCluster",
    "ModifyInstanceFleet",
    "PutAutoScalingPolicy",
    "PutAutoTerminationPolicy",
    "PutBlockPublicAccessConfiguration",
    "PutManagedScalingPolicy",
    "RemoveAutoScalingPolicy",
    "RemoveAutoTerminationPolicy",
    "RemoveManagedScalingPolicy",
    "RemoveTags",
    "RunJobFlow",
    "SetKeepJobFlowAliveWhenNoSteps",
    "SetTerminationProtection",
    "SetUnhealthyNodeReplacement",
    "SetVisibleToAllUsers",
    "StartNotebookExecution",
    "StartSession",
    "StopNotebookExecution",
    "TerminateJobFlows",
    "TerminateSession",
    "UpdateStudio",
    "UpdateStudioSessionMapping",
];
