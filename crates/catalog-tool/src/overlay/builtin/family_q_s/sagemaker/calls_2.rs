use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListAutoMLJobs",
        items: "AutoMLJobSummaries",
        identity: ResourceIdentity::Arn("AutoMLJobArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListClusterSchedulerConfigs",
        items: "ClusterSchedulerConfigSummaries",
        identity: ResourceIdentity::Arn("ClusterSchedulerConfigArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListCompilationJobs",
        items: "CompilationJobSummaries",
        identity: ResourceIdentity::Arn("CompilationJobArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListComputeQuotas",
        items: "ComputeQuotaSummaries",
        identity: ResourceIdentity::Arn("ComputeQuotaArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListDataQualityJobDefinitions",
        items: "JobDefinitionSummaries",
        identity: ResourceIdentity::Arn("MonitoringJobDefinitionArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListFlowDefinitions",
        items: "FlowDefinitionSummaries",
        identity: ResourceIdentity::Arn("FlowDefinitionArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListHubs",
        items: "HubSummaries",
        identity: ResourceIdentity::Arn("HubArn"),
        ..Inventory::NEXT_REGION
    },
];
