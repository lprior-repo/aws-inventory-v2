use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = inventory_calls! {
    Arn("ListAutoMLJobs", "AutoMLJobSummaries", "AutoMLJobArn"),
    Arn(
        "ListClusterSchedulerConfigs",
        "ClusterSchedulerConfigSummaries",
        "ClusterSchedulerConfigArn"
    ),
    Arn("ListCompilationJobs", "CompilationJobSummaries", "CompilationJobArn"),
    Arn("ListComputeQuotas", "ComputeQuotaSummaries", "ComputeQuotaArn"),
    Arn(
        "ListDataQualityJobDefinitions",
        "JobDefinitionSummaries",
        "MonitoringJobDefinitionArn"
    ),
    Arn("ListFlowDefinitions", "FlowDefinitionSummaries", "FlowDefinitionArn"),
    Arn("ListHubs", "HubSummaries", "HubArn"),
};
