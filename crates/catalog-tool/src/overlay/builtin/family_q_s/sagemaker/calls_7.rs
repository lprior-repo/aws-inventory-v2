use super::super::construction::{Input, Inventory, arn, correlated, key};

pub(super) const CALLS: &[Inventory] = &[
    arn(
        "ListCodeRepositories",
        "CodeRepositorySummaryList",
        "CodeRepositoryArn",
    ),
    arn(
        "ListInferenceRecommendationsJobs",
        "InferenceRecommendationsJobs",
        "JobArn",
    ),
    key("ListApps", "Apps", &["DomainId", "AppType", "AppName"]).query(&[
        "DomainId",
        "UserProfileName",
        "SpaceName",
    ]),
    correlated(
        "ListAliases",
        "SageMakerImageVersionAliases",
        "ImageName",
        &["$"],
    )
    .input(&[Input::Parent("ImageName", "ListImages", "ImageName")]),
    correlated(
        "ListCandidatesForAutoMLJob",
        "Candidates",
        "AutoMLJobName",
        &["CandidateName"],
    )
    .input(&[Input::Parent(
        "AutoMLJobName",
        "ListAutoMLJobs",
        "AutoMLJobName",
    )]),
    key("ListClusterEvents", "Events", &["ClusterName", "EventId"])
        .input(&[Input::Parent("ClusterName", "ListClusters", "ClusterName")])
        .query(&["ClusterName"]),
    key("ListClusterExtensions", "Extensions", &["ExtensionArn"]).input(&[Input::Parent(
        "ClusterArn",
        "ListClusters",
        "ClusterArn",
    )]),
    correlated(
        "DescribeTrainingPlanExtensionHistory",
        "TrainingPlanExtensions",
        "TrainingPlanArn",
        &["TrainingPlanExtensionOfferingId"],
    )
    .input(&[Input::Parent(
        "TrainingPlanArn",
        "ListTrainingPlans",
        "TrainingPlanArn",
    )]),
    correlated(
        "ListClusterNodes",
        "ClusterNodeSummaries",
        "ClusterName",
        &["InstanceId"],
    )
    .input(&[Input::Parent("ClusterName", "ListClusters", "ClusterName")]),
];
