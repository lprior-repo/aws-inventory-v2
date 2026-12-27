use super::super::construction::{Inventory, arn};

pub(super) const CALLS: &[Inventory] = &[
    arn(
        "ListEarthObservationJobs",
        "EarthObservationJobSummaries",
        "Arn",
    )
    .tags("Tags"),
    arn(
        "ListVectorEnrichmentJobs",
        "VectorEnrichmentJobSummaries",
        "Arn",
    )
    .tags("Tags"),
];
