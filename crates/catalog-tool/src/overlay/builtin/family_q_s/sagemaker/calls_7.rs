use super::super::construction::{Input, Inventory};

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn(
        "ListCodeRepositories",
        "CodeRepositorySummaryList",
        "CodeRepositoryArn",
        Inventory::NEXT_REGION,
    ),
    Inventory::arn(
        "ListInferenceRecommendationsJobs",
        "InferenceRecommendationsJobs",
        "JobArn",
        Inventory::NEXT_REGION,
    ),
    Inventory::key(
        "ListApps",
        "Apps",
        &["DomainId", "AppType", "AppName"],
        Inventory::NEXT_REGION,
    )
    .query(&["DomainId", "UserProfileName", "SpaceName"]),
    Inventory::correlated(
        "ListAliases",
        "SageMakerImageVersionAliases",
        "ImageName",
        &["$"],
        Inventory::NEXT_REGION,
    )
    .input(&[Input::Parent("ImageName", "ListImages", "ImageName")]),
    Inventory::correlated(
        "ListCandidatesForAutoMLJob",
        "Candidates",
        "AutoMLJobName",
        &["CandidateName"],
        Inventory::NEXT_REGION,
    )
    .input(&[Input::Parent(
        "AutoMLJobName",
        "ListAutoMLJobs",
        "AutoMLJobName",
    )]),
    Inventory::key(
        "ListClusterEvents",
        "Events",
        &["ClusterName", "EventId"],
        Inventory::NEXT_REGION,
    )
    .input(&[Input::Parent("ClusterName", "ListClusters", "ClusterName")])
    .query(&["ClusterName"]),
    Inventory::key(
        "ListClusterExtensions",
        "Extensions",
        &["ExtensionArn"],
        Inventory::NEXT_REGION,
    )
    .input(&[Input::Parent("ClusterArn", "ListClusters", "ClusterArn")]),
    Inventory::correlated(
        "DescribeTrainingPlanExtensionHistory",
        "TrainingPlanExtensions",
        "TrainingPlanArn",
        &["TrainingPlanExtensionOfferingId"],
        Inventory::NEXT_REGION,
    )
    .input(&[Input::Parent(
        "TrainingPlanArn",
        "ListTrainingPlans",
        "TrainingPlanArn",
    )]),
    Inventory::correlated(
        "ListClusterNodes",
        "ClusterNodeSummaries",
        "ClusterName",
        &["InstanceId"],
        Inventory::NEXT_REGION,
    )
    .input(&[Input::Parent("ClusterName", "ListClusters", "ClusterName")]),
];
