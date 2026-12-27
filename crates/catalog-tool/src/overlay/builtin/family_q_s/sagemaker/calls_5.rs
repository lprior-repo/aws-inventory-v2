use super::super::construction::{Inventory, arn, key};

pub(super) const CALLS: &[Inventory] = &[
    arn(
        "ListTrialComponents",
        "TrialComponentSummaries",
        "TrialComponentArn",
    ),
    arn("ListWorkforces", "Workforces", "WorkforceArn"),
    arn("ListWorkteams", "Workteams", "WorkteamArn"),
    arn("ListActions", "ActionSummaries", "ActionArn"),
    arn("ListArtifacts", "ArtifactSummaries", "ArtifactArn"),
    arn("ListContexts", "ContextSummaries", "ContextArn"),
    key(
        "ListAssociations",
        "AssociationSummaries",
        &["SourceArn", "DestinationArn", "AssociationType"],
    ),
    arn(
        "ListAIBenchmarkJobs",
        "AIBenchmarkJobs",
        "AIBenchmarkJobArn",
    ),
    arn(
        "ListAIRecommendationJobs",
        "AIRecommendationJobs",
        "AIRecommendationJobArn",
    ),
    arn(
        "ListAIWorkloadConfigs",
        "AIWorkloadConfigs",
        "AIWorkloadConfigArn",
    ),
];
