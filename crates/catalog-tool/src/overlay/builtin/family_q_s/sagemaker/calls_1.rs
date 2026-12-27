use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListPipelines",
        items: "PipelineSummaries",
        identity: ResourceIdentity::Arn("PipelineArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListExperiments",
        items: "ExperimentSummaries",
        identity: ResourceIdentity::Arn("ExperimentArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListTrials",
        items: "TrialSummaries",
        identity: ResourceIdentity::Arn("TrialArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListImages",
        items: "Images",
        identity: ResourceIdentity::Arn("ImageArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListClusters",
        items: "ClusterSummaries",
        identity: ResourceIdentity::Arn("ClusterArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListMlflowTrackingServers",
        items: "TrackingServerSummaries",
        identity: ResourceIdentity::Arn("TrackingServerArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListMlflowApps",
        items: "Summaries",
        identity: ResourceIdentity::Arn("Arn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListInferenceComponents",
        items: "InferenceComponents",
        identity: ResourceIdentity::Arn("InferenceComponentArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListAlgorithms",
        items: "AlgorithmSummaryList",
        identity: ResourceIdentity::Arn("AlgorithmArn"),
        ..Inventory::NEXT_REGION
    },
];
