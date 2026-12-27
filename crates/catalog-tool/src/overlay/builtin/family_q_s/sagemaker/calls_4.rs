use super::super::construction::{Input, Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListOptimizationJobs",
        items: "OptimizationJobSummaries",
        identity: ResourceIdentity::Arn("OptimizationJobArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListPartnerApps",
        items: "Summaries",
        identity: ResourceIdentity::Arn("Arn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListProcessingJobs",
        items: "ProcessingJobSummaries",
        identity: ResourceIdentity::Arn("ProcessingJobArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListProjects",
        items: "ProjectSummaryList",
        identity: ResourceIdentity::Arn("ProjectArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListResourceCatalogs",
        items: "ResourceCatalogs",
        identity: ResourceIdentity::Arn("ResourceCatalogArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListStudioLifecycleConfigs",
        items: "StudioLifecycleConfigs",
        identity: ResourceIdentity::Arn("StudioLifecycleConfigArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListTrainingJobs",
        items: "TrainingJobSummaries",
        identity: ResourceIdentity::Arn("TrainingJobArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListTrainingPlans",
        items: "TrainingPlanSummaries",
        identity: ResourceIdentity::Arn("TrainingPlanArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListTrainingSessions",
        items: "TrainingSessionSummaries",
        identity: ResourceIdentity::Arn("TrainingSessionArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListTransformJobs",
        items: "TransformJobSummaries",
        identity: ResourceIdentity::Arn("TransformJobArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListCapacityReservations",
        items: "CapacityReservationSummaries",
        identity: ResourceIdentity::Arn("SMCapacityReservationArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListGlobalInferenceGateways",
        items: "GlobalInferenceGatewaySummaries",
        identity: ResourceIdentity::Arn("Arn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListInferenceRouters",
        items: "InferenceRouters",
        identity: ResourceIdentity::Arn("InferenceRouterArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListInferenceGateways",
        items: "InferenceGatewaySummaries",
        identity: ResourceIdentity::Correlated("Identifier", &["ClusterArn", "Namespace", "Name"]),
        input: &[Input::Parent(
            "Identifier",
            "ListGlobalInferenceGateways",
            "Arn",
        )],
        ..Inventory::NEXT_REGION
    },
];
