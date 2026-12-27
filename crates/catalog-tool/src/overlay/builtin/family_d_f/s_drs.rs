use super::support::{Review, arn, inventory_rows, karn, kkey, next};

service_policy! {
    "drs", inventory_rows! {
        "DescribeJobs" => listed("items", arn(), next(), &["arn", "jobID", "type", "status"])
            .tags("tags"),
        "DescribeLaunchConfigurationTemplates" => listed("items", arn(), next(),
            &["arn", "launchConfigurationTemplateID", "targetInstanceTypeRightSizingMethod"]).tags("tags"),
        "DescribeRecoveryInstances" => listed("items", arn(), next(),
            &["arn", "ec2InstanceID", "ec2InstanceState", "jobID", "recoveryInstanceID", "sourceServerID"])
            .tags("tags"),
        "DescribeReplicationConfigurationTemplates" => listed("items", arn(), next(),
            &["arn", "ebsEncryptionKeyArn", "replicationConfigurationTemplateID", "stagingAreaSubnetId", "replicationServerInstanceType", "defaultLargeStagingDiskType"])
            .tags("tags"),
        "DescribeSourceNetworks" => listed("items", arn(), next(),
            &["arn", "sourceNetworkID", "sourceVpcID", "replicationStatus", "replicationStatusDetails", "cfnStackName", "sourceAccountID", "launchedVpcID"])
            .tags("tags"),
        "DescribeSourceServers" => listed("items", arn(), next(),
            &["arn", "sourceServerID", "recoveryInstanceId", "sourceNetworkID"]).tags("tags"),
        "DescribeRecoverySnapshots" => bound("items", kkey(&["snapshotID"]), next(),
            &[("sourceServerID", "DescribeSourceServers", "sourceServerID")],
            &["snapshotID", "sourceServerID", "timestamp", "expectedTimestamp"]),
        "ListRecoveryPlans" => listed("recoveryPlans", karn("recoveryPlanArn"), next(),
            &["recoveryPlanArn", "name", "status"]),
        "ListRecoveryPlanExecutions" => listed("recoveryPlanExecutions", karn("recoveryPlanExecutionArn"),
            next(), &["recoveryPlanExecutionArn", "status"]),
        "ListRecoveryPlanSteps" => bound("recoveryPlanSteps", karn("recoveryPlanStepArn"), next(),
            &[("recoveryPlanArn", "ListRecoveryPlans", "recoveryPlanArn")],
            &["recoveryPlanStepArn", "stepName"]),
        "ListRecoveryPlanExecutionSteps" => bound("recoveryPlanExecutionSteps",
            karn("recoveryPlanExecutionStepArn"), next(),
            &[("recoveryPlanExecutionArn", "ListRecoveryPlanExecutions", "recoveryPlanExecutionArn")],
            &["recoveryPlanExecutionStepArn", "stepName", "status"]),
    }?;
    defer {
        CreateLaunchConfigurationTemplate => Review::Summary("Creates a new Launch Configuration Template."),
        InitializeService => Review::Summary("Initialize Elastic Disaster Recovery."),
        ListStagingAccounts => Review::Custom("Returns IDs for staging accounts associated with extended source servers, not inventory resources owned by the current account.", "Returns an array of staging accounts for existing extended source servers."),
    }
    model: MODEL_DEFERRALS;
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
