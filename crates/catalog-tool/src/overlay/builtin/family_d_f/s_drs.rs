use super::support::{inventory_rows, karn, kkey, reviewed_with_model_deferrals, tok};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "drs",
        inventory_rows! {
            "DescribeJobs" => listed("items", karn("arn"), tok("nextToken"), &["arn", "jobID", "type", "status"])
                .tags("tags"),
            "DescribeLaunchConfigurationTemplates" => listed("items", karn("arn"), tok("nextToken"),
                &["arn", "launchConfigurationTemplateID", "targetInstanceTypeRightSizingMethod"]).tags("tags"),
            "DescribeRecoveryInstances" => listed("items", karn("arn"), tok("nextToken"),
                &["arn", "ec2InstanceID", "ec2InstanceState", "jobID", "recoveryInstanceID", "sourceServerID"])
                .tags("tags"),
            "DescribeReplicationConfigurationTemplates" => listed("items", karn("arn"), tok("nextToken"),
                &["arn", "ebsEncryptionKeyArn", "replicationConfigurationTemplateID", "stagingAreaSubnetId", "replicationServerInstanceType", "defaultLargeStagingDiskType"])
                .tags("tags"),
            "DescribeSourceNetworks" => listed("items", karn("arn"), tok("nextToken"),
                &["arn", "sourceNetworkID", "sourceVpcID", "replicationStatus", "replicationStatusDetails", "cfnStackName", "sourceAccountID", "launchedVpcID"])
                .tags("tags"),
            "DescribeSourceServers" => listed("items", karn("arn"), tok("nextToken"),
                &["arn", "sourceServerID", "recoveryInstanceId", "sourceNetworkID"]).tags("tags"),
            "DescribeRecoverySnapshots" => bound("items", kkey(&["snapshotID"]), tok("nextToken"),
                &[("sourceServerID", "DescribeSourceServers", "sourceServerID")],
                &["snapshotID", "sourceServerID", "timestamp", "expectedTimestamp"]),
            "ListRecoveryPlans" => listed("recoveryPlans", karn("recoveryPlanArn"), tok("nextToken"),
                &["recoveryPlanArn", "name", "status"]),
            "ListRecoveryPlanExecutions" => listed("recoveryPlanExecutions", karn("recoveryPlanExecutionArn"),
                tok("nextToken"), &["recoveryPlanExecutionArn", "status"]),
            "ListRecoveryPlanSteps" => bound("recoveryPlanSteps", karn("recoveryPlanStepArn"), tok("nextToken"),
                &[("recoveryPlanArn", "ListRecoveryPlans", "recoveryPlanArn")],
                &["recoveryPlanStepArn", "stepName"]),
            "ListRecoveryPlanExecutionSteps" => bound("recoveryPlanExecutionSteps",
                karn("recoveryPlanExecutionStepArn"), tok("nextToken"),
                &[("recoveryPlanExecutionArn", "ListRecoveryPlanExecutions", "recoveryPlanExecutionArn")],
                &["recoveryPlanExecutionStepArn", "stepName", "status"]),
        }?,
        &[
            super::s_drs_decisions_0::ENTRIES,
            super::s_drs_decisions_1::ENTRIES,
        ],
        &[],
        MODEL_DEFERRALS,
    )
}

super::super::lowering::model_deferrals! { pub(super),
    AssociateSourceNetworkStack, CancelRecoveryPlanExecution, CreateExtendedSourceServer,
    CreateRecoveryPlan, CreateRecoveryPlanStep, CreateReplicationConfigurationTemplate,
    CreateSourceNetwork, DeleteJob, DeleteLaunchAction, DeleteLaunchConfigurationTemplate,
    DeleteRecoveryInstance, DeleteRecoveryPlan, DeleteRecoveryPlanExecution, DeleteRecoveryPlanStep,
    DeleteReplicationConfigurationTemplate, DeleteSourceNetwork, DeleteSourceServer,
    DescribeJobLogItems, DisconnectRecoveryInstance, DisconnectSourceServer,
    ExportSourceNetworkCfnTemplate, GetFailbackReplicationConfiguration, GetLaunchConfiguration,
    GetRecoveryPlan, GetRecoveryPlanExecution, GetRecoveryPlanExecutionStep, GetRecoveryPlanStep,
    GetReplicationConfiguration, ListExtensibleSourceServers, ListLaunchActions,
    ListTagsForResource, PutLaunchAction, ReorderRecoveryPlanSteps, RetryDataReplication,
    RetryRecoveryPlanExecutionStep, ReverseReplication, StartFailbackLaunch, StartRecovery,
    StartRecoveryPlanExecution, StartReplication, StartSourceNetworkRecovery,
    StartSourceNetworkReplication, StopFailback, StopReplication, StopSourceNetworkReplication,
    TagResource, TerminateRecoveryInstances, UntagResource, UpdateFailbackReplicationConfiguration,
    UpdateLaunchConfiguration, UpdateLaunchConfigurationTemplate, UpdateRecoveryPlan,
    UpdateRecoveryPlanExecutionStep, UpdateRecoveryPlanStep, UpdateReplicationConfiguration,
    UpdateReplicationConfigurationTemplate,
}
