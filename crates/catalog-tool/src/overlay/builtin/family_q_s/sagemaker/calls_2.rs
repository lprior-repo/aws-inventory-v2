use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn(
        "ListAutoMLJobs",
        "AutoMLJobSummaries",
        "AutoMLJobArn",
        Inventory::NEXT_REGION,
    ),
    Inventory::arn(
        "ListClusterSchedulerConfigs",
        "ClusterSchedulerConfigSummaries",
        "ClusterSchedulerConfigArn",
        Inventory::NEXT_REGION,
    ),
    Inventory::arn(
        "ListCompilationJobs",
        "CompilationJobSummaries",
        "CompilationJobArn",
        Inventory::NEXT_REGION,
    ),
    Inventory::arn(
        "ListComputeQuotas",
        "ComputeQuotaSummaries",
        "ComputeQuotaArn",
        Inventory::NEXT_REGION,
    ),
    Inventory::arn(
        "ListDataQualityJobDefinitions",
        "JobDefinitionSummaries",
        "MonitoringJobDefinitionArn",
        Inventory::NEXT_REGION,
    ),
    Inventory::arn(
        "ListFlowDefinitions",
        "FlowDefinitionSummaries",
        "FlowDefinitionArn",
        Inventory::NEXT_REGION,
    ),
    Inventory::arn("ListHubs", "HubSummaries", "HubArn", Inventory::NEXT_REGION),
];
