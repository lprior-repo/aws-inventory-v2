use super::super::construction::{Input, Inventory, arn, correlated};

pub(super) const CALLS: &[Inventory] = &[
    arn(
        "ListOptimizationJobs",
        "OptimizationJobSummaries",
        "OptimizationJobArn",
    ),
    arn("ListPartnerApps", "Summaries", "Arn"),
    arn(
        "ListProcessingJobs",
        "ProcessingJobSummaries",
        "ProcessingJobArn",
    ),
    arn("ListProjects", "ProjectSummaryList", "ProjectArn"),
    arn(
        "ListResourceCatalogs",
        "ResourceCatalogs",
        "ResourceCatalogArn",
    ),
    arn(
        "ListStudioLifecycleConfigs",
        "StudioLifecycleConfigs",
        "StudioLifecycleConfigArn",
    ),
    arn("ListTrainingJobs", "TrainingJobSummaries", "TrainingJobArn"),
    arn(
        "ListTrainingPlans",
        "TrainingPlanSummaries",
        "TrainingPlanArn",
    ),
    arn(
        "ListTrainingSessions",
        "TrainingSessionSummaries",
        "TrainingSessionArn",
    ),
    arn(
        "ListTransformJobs",
        "TransformJobSummaries",
        "TransformJobArn",
    ),
    arn(
        "ListCapacityReservations",
        "CapacityReservationSummaries",
        "SMCapacityReservationArn",
    ),
    arn(
        "ListGlobalInferenceGateways",
        "GlobalInferenceGatewaySummaries",
        "Arn",
    ),
    arn(
        "ListInferenceRouters",
        "InferenceRouters",
        "InferenceRouterArn",
    ),
    correlated(
        "ListInferenceGateways",
        "InferenceGatewaySummaries",
        "Identifier",
        &["ClusterArn", "Namespace", "Name"],
    )
    .input(&[Input::Parent(
        "Identifier",
        "ListGlobalInferenceGateways",
        "Arn",
    )]),
];
