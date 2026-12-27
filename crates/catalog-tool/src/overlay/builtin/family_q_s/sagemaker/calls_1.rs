use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn(
        "ListPipelines",
        "PipelineSummaries",
        "PipelineArn",
        Inventory::NEXT_REGION,
    ),
    Inventory::arn(
        "ListExperiments",
        "ExperimentSummaries",
        "ExperimentArn",
        Inventory::NEXT_REGION,
    ),
    Inventory::arn(
        "ListTrials",
        "TrialSummaries",
        "TrialArn",
        Inventory::NEXT_REGION,
    ),
    Inventory::arn("ListImages", "Images", "ImageArn", Inventory::NEXT_REGION),
    Inventory::arn(
        "ListClusters",
        "ClusterSummaries",
        "ClusterArn",
        Inventory::NEXT_REGION,
    ),
    Inventory::arn(
        "ListMlflowTrackingServers",
        "TrackingServerSummaries",
        "TrackingServerArn",
        Inventory::NEXT_REGION,
    ),
    Inventory::arn("ListMlflowApps", "Summaries", "Arn", Inventory::NEXT_REGION),
    Inventory::arn(
        "ListInferenceComponents",
        "InferenceComponents",
        "InferenceComponentArn",
        Inventory::NEXT_REGION,
    ),
    Inventory::arn(
        "ListAlgorithms",
        "AlgorithmSummaryList",
        "AlgorithmArn",
        Inventory::NEXT_REGION,
    ),
];
