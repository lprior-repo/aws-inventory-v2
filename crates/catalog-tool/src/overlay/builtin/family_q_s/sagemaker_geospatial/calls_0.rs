use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn(
        "ListEarthObservationJobs",
        "EarthObservationJobSummaries",
        "Arn",
        Inventory::NEXT_REGION,
    )
    .tags("Tags"),
    Inventory::arn(
        "ListVectorEnrichmentJobs",
        "VectorEnrichmentJobSummaries",
        "Arn",
        Inventory::NEXT_REGION,
    )
    .tags("Tags"),
];
