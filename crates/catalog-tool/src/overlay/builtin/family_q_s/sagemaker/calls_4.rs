use super::super::construction::{Input, Inventory};

pub(super) const CALLS: &[Inventory] = inventory_calls! {
    Arn(
        "ListOptimizationJobs",
        "OptimizationJobSummaries",
        "OptimizationJobArn"
    ),
    Arn("ListPartnerApps", "Summaries", "Arn"),
    Arn("ListProcessingJobs", "ProcessingJobSummaries", "ProcessingJobArn"),
    Arn("ListProjects", "ProjectSummaryList", "ProjectArn"),
    Arn("ListResourceCatalogs", "ResourceCatalogs", "ResourceCatalogArn"),
    Arn(
        "ListStudioLifecycleConfigs",
        "StudioLifecycleConfigs",
        "StudioLifecycleConfigArn"
    ),
    Arn("ListTrainingJobs", "TrainingJobSummaries", "TrainingJobArn"),
    Arn("ListTrainingPlans", "TrainingPlanSummaries", "TrainingPlanArn"),
    Arn("ListTrainingSessions", "TrainingSessionSummaries", "TrainingSessionArn"),
    Arn("ListTransformJobs", "TransformJobSummaries", "TransformJobArn"),
    Arn(
        "ListCapacityReservations",
        "CapacityReservationSummaries",
        "SMCapacityReservationArn"
    ),
    Arn(
        "ListGlobalInferenceGateways",
        "GlobalInferenceGatewaySummaries",
        "Arn"
    ),
    Arn("ListInferenceRouters", "InferenceRouters", "InferenceRouterArn"),
    Correlated(
        "ListInferenceGateways",
        "InferenceGatewaySummaries",
        "Identifier",
        &["ClusterArn", "Namespace", "Name"]
    )
    .input(&[Input::Parent(
        "Identifier",
        "ListGlobalInferenceGateways",
        "Arn"
    )]),
};
