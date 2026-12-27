use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = inventory_calls! {
    Arn("ListPipelines", "PipelineSummaries", "PipelineArn"),
    Arn("ListExperiments", "ExperimentSummaries", "ExperimentArn"),
    Arn("ListTrials", "TrialSummaries", "TrialArn"),
    Arn("ListImages", "Images", "ImageArn"),
    Arn("ListClusters", "ClusterSummaries", "ClusterArn"),
    Arn(
        "ListMlflowTrackingServers",
        "TrackingServerSummaries",
        "TrackingServerArn"
    ),
    Arn("ListMlflowApps", "Summaries", "Arn"),
    Arn("ListInferenceComponents", "InferenceComponents", "InferenceComponentArn"),
    Arn("ListAlgorithms", "AlgorithmSummaryList", "AlgorithmArn"),
};
