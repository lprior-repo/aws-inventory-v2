use super::support::{
    arn_paged, bound, correlated, fixed_value, inventory, key_paged, queried,
    reviewed_with_model_deferrals, token,
};
use crate::classes::DenyReason;
use crate::overlay::{FixedValue, NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "emr",
        vec![
            queried(
                arn_paged("ListClusters", "Clusters", "ClusterArn", "Marker")?,
                &["ClusterArn", "Id", "Name"],
            )?,
            queried(
                key_paged(
                    "ListSecurityConfigurations",
                    "SecurityConfigurations",
                    &["Name"],
                    "Marker",
                )?,
                &["Name"],
            )?,
            queried(
                key_paged("ListStudios", "Studios", &["StudioId"], "Marker")?,
                &["StudioId", "Name", "VpcId"],
            )?,
            fixed_value(
                queried(
                    key_paged(
                        "ListNotebookExecutions",
                        "NotebookExecutions",
                        &["NotebookExecutionId"],
                        "Marker",
                    )?,
                    &[
                        "NotebookExecutionId",
                        "EditorId",
                        "NotebookExecutionName",
                        "Status",
                    ],
                )?,
                "From",
                FixedValue::Timestamp(inventory_core::record::Time::new(0, 0).map_err(|_| {
                    NameError {
                        value: "epoch timestamp".to_owned(),
                    }
                })?),
            )?,
            bound(
                queried(
                    key_paged(
                        "ListStudioSessionMappings",
                        "SessionMappings",
                        &["StudioId", "IdentityType", "IdentityId"],
                        "Marker",
                    )?,
                    &["StudioId", "IdentityType", "IdentityId", "SessionPolicyArn"],
                )?,
                &[("StudioId", "ListStudios", "StudioId")],
            )?,
            bound(
                queried(
                    inventory(
                        "ListInstanceFleets",
                        "InstanceFleets",
                        correlated(&["ClusterId"], &["Id"])?,
                        token("Marker", "Marker")?,
                    )?,
                    &[
                        "Id",
                        "Name",
                        "Status",
                        "InstanceFleetType",
                        "TargetOnDemandCapacity",
                        "TargetSpotCapacity",
                        "ProvisionedOnDemandCapacity",
                        "ProvisionedSpotCapacity",
                    ],
                )?,
                &[("ClusterId", "ListClusters", "Id")],
            )?,
            bound(
                queried(
                    inventory(
                        "ListInstanceGroups",
                        "InstanceGroups",
                        correlated(&["ClusterId"], &["Id"])?,
                        token("Marker", "Marker")?,
                    )?,
                    &[
                        "Id",
                        "Name",
                        "InstanceGroupType",
                        "Market",
                        "InstanceType",
                        "RequestedInstanceCount",
                        "RunningInstanceCount",
                        "Status",
                    ],
                )?,
                &[("ClusterId", "ListClusters", "Id")],
            )?,
            bound(
                queried(
                    inventory(
                        "ListSteps",
                        "Steps",
                        correlated(&["ClusterId"], &["Id"])?,
                        token("Marker", "Marker")?,
                    )?,
                    &["Id", "Name", "Status", "ActionOnFailure"],
                )?,
                &[("ClusterId", "ListClusters", "Id")],
            )?,
        ],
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
