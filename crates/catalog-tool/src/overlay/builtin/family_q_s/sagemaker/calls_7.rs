use super::super::construction::{Input, Inventory};

pub(super) const CALLS: &[Inventory] = inventory_calls! {
    Arn(
        "ListCodeRepositories",
        "CodeRepositorySummaryList",
        "CodeRepositoryArn"
    ),
    Arn(
        "ListInferenceRecommendationsJobs",
        "InferenceRecommendationsJobs",
        "JobArn"
    ),
    Key("ListApps", "Apps", &["DomainId", "AppType", "AppName"])
        .query(&["DomainId", "UserProfileName", "SpaceName"]),
    Correlated(
        "ListAliases",
        "SageMakerImageVersionAliases",
        "ImageName",
        &["$"]
    )
    .input(&[Input::Parent("ImageName", "ListImages", "ImageName")]),
    Correlated(
        "ListCandidatesForAutoMLJob",
        "Candidates",
        "AutoMLJobName",
        &["CandidateName"]
    )
    .input(&[Input::Parent(
        "AutoMLJobName",
        "ListAutoMLJobs",
        "AutoMLJobName"
    )]),
    Key("ListClusterEvents", "Events", &["ClusterName", "EventId"])
        .input(&[Input::Parent("ClusterName", "ListClusters", "ClusterName")])
        .query(&["ClusterName"]),
    Key("ListClusterExtensions", "Extensions", &["ExtensionArn"])
        .input(&[Input::Parent("ClusterArn", "ListClusters", "ClusterArn")]),
    Correlated(
        "DescribeTrainingPlanExtensionHistory",
        "TrainingPlanExtensions",
        "TrainingPlanArn",
        &["TrainingPlanExtensionOfferingId"]
    )
    .input(&[Input::Parent(
        "TrainingPlanArn",
        "ListTrainingPlans",
        "TrainingPlanArn"
    )]),
    Correlated(
        "ListClusterNodes",
        "ClusterNodeSummaries",
        "ClusterName",
        &["InstanceId"]
    )
    .input(&[Input::Parent("ClusterName", "ListClusters", "ClusterName")]),
};
