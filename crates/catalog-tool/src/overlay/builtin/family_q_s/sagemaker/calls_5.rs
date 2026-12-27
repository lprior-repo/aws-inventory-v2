use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListTrialComponents",
        items: "TrialComponentSummaries",
        identity: ResourceIdentity::Arn("TrialComponentArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListWorkforces",
        items: "Workforces",
        identity: ResourceIdentity::Arn("WorkforceArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListWorkteams",
        items: "Workteams",
        identity: ResourceIdentity::Arn("WorkteamArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListActions",
        items: "ActionSummaries",
        identity: ResourceIdentity::Arn("ActionArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListArtifacts",
        items: "ArtifactSummaries",
        identity: ResourceIdentity::Arn("ArtifactArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListContexts",
        items: "ContextSummaries",
        identity: ResourceIdentity::Arn("ContextArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListAssociations",
        items: "AssociationSummaries",
        identity: ResourceIdentity::Key(&["SourceArn", "DestinationArn", "AssociationType"]),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListAIBenchmarkJobs",
        items: "AIBenchmarkJobs",
        identity: ResourceIdentity::Arn("AIBenchmarkJobArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListAIRecommendationJobs",
        items: "AIRecommendationJobs",
        identity: ResourceIdentity::Arn("AIRecommendationJobArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListAIWorkloadConfigs",
        items: "AIWorkloadConfigs",
        identity: ResourceIdentity::Arn("AIWorkloadConfigArn"),
        ..Inventory::NEXT_REGION
    },
];
