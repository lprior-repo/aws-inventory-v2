use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListEarthObservationJobs",
        items: "EarthObservationJobSummaries",
        identity: ResourceIdentity::Arn("Arn"),
        tags: Some("Tags"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListVectorEnrichmentJobs",
        items: "VectorEnrichmentJobSummaries",
        identity: ResourceIdentity::Arn("Arn"),
        tags: Some("Tags"),
        ..Inventory::NEXT_REGION
    },
];
