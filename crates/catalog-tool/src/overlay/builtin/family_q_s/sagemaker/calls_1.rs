use super::super::construction::{Inventory, arn};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListPipelines", "PipelineSummaries", "PipelineArn"),
    arn("ListExperiments", "ExperimentSummaries", "ExperimentArn"),
    arn("ListTrials", "TrialSummaries", "TrialArn"),
    arn("ListImages", "Images", "ImageArn"),
    arn("ListClusters", "ClusterSummaries", "ClusterArn"),
    arn(
        "ListMlflowTrackingServers",
        "TrackingServerSummaries",
        "TrackingServerArn",
    ),
    arn("ListMlflowApps", "Summaries", "Arn"),
    arn(
        "ListInferenceComponents",
        "InferenceComponents",
        "InferenceComponentArn",
    ),
    arn("ListAlgorithms", "AlgorithmSummaryList", "AlgorithmArn"),
];
