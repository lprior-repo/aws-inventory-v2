use super::super::construction::{Inventory, arn};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListAutoMLJobs", "AutoMLJobSummaries", "AutoMLJobArn"),
    arn(
        "ListClusterSchedulerConfigs",
        "ClusterSchedulerConfigSummaries",
        "ClusterSchedulerConfigArn",
    ),
    arn(
        "ListCompilationJobs",
        "CompilationJobSummaries",
        "CompilationJobArn",
    ),
    arn(
        "ListComputeQuotas",
        "ComputeQuotaSummaries",
        "ComputeQuotaArn",
    ),
    arn(
        "ListDataQualityJobDefinitions",
        "JobDefinitionSummaries",
        "MonitoringJobDefinitionArn",
    ),
    arn(
        "ListFlowDefinitions",
        "FlowDefinitionSummaries",
        "FlowDefinitionArn",
    ),
    arn("ListHubs", "HubSummaries", "HubArn"),
];
