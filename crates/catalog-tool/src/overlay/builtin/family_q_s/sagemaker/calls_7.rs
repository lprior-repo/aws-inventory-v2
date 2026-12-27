use super::super::construction::{Input, Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListCodeRepositories",
        items: "CodeRepositorySummaryList",
        identity: ResourceIdentity::Arn("CodeRepositoryArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListInferenceRecommendationsJobs",
        items: "InferenceRecommendationsJobs",
        identity: ResourceIdentity::Arn("JobArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListApps",
        items: "Apps",
        identity: ResourceIdentity::Key(&["DomainId", "AppType", "AppName"]),
        queryable: &["DomainId", "UserProfileName", "SpaceName"],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListAliases",
        items: "SageMakerImageVersionAliases",
        identity: ResourceIdentity::Correlated("ImageName", &["$"]),
        input: &[Input::Parent("ImageName", "ListImages", "ImageName")],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListCandidatesForAutoMLJob",
        items: "Candidates",
        identity: ResourceIdentity::Correlated("AutoMLJobName", &["CandidateName"]),
        input: &[Input::Parent(
            "AutoMLJobName",
            "ListAutoMLJobs",
            "AutoMLJobName",
        )],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListClusterEvents",
        items: "Events",
        identity: ResourceIdentity::Key(&["ClusterName", "EventId"]),
        input: &[Input::Parent("ClusterName", "ListClusters", "ClusterName")],
        queryable: &["ClusterName"],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListClusterExtensions",
        items: "Extensions",
        identity: ResourceIdentity::Key(&["ExtensionArn"]),
        input: &[Input::Parent("ClusterArn", "ListClusters", "ClusterArn")],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "DescribeTrainingPlanExtensionHistory",
        items: "TrainingPlanExtensions",
        identity: ResourceIdentity::Correlated(
            "TrainingPlanArn",
            &["TrainingPlanExtensionOfferingId"],
        ),
        input: &[Input::Parent(
            "TrainingPlanArn",
            "ListTrainingPlans",
            "TrainingPlanArn",
        )],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListClusterNodes",
        items: "ClusterNodeSummaries",
        identity: ResourceIdentity::Correlated("ClusterName", &["InstanceId"]),
        input: &[Input::Parent("ClusterName", "ListClusters", "ClusterName")],
        ..Inventory::NEXT_REGION
    },
];
