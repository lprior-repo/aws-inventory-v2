use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = inventory_calls! {
    Arn("ListTrialComponents", "TrialComponentSummaries", "TrialComponentArn"),
    Arn("ListWorkforces", "Workforces", "WorkforceArn"),
    Arn("ListWorkteams", "Workteams", "WorkteamArn"),
    Arn("ListActions", "ActionSummaries", "ActionArn"),
    Arn("ListArtifacts", "ArtifactSummaries", "ArtifactArn"),
    Arn("ListContexts", "ContextSummaries", "ContextArn"),
    Key(
        "ListAssociations",
        "AssociationSummaries",
        &["SourceArn", "DestinationArn", "AssociationType"]
    ),
    Arn("ListAIBenchmarkJobs", "AIBenchmarkJobs", "AIBenchmarkJobArn"),
    Arn(
        "ListAIRecommendationJobs",
        "AIRecommendationJobs",
        "AIRecommendationJobArn"
    ),
    Arn("ListAIWorkloadConfigs", "AIWorkloadConfigs", "AIWorkloadConfigArn"),
};
