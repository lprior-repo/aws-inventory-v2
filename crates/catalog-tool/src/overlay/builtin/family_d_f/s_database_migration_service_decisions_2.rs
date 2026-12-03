use super::s_database_migration_service_decisions_1::FLEET_ADVISOR_RETIRED;

pub(super) const ENTRIES: &[(&str, &str)] = &[
    (
        "ListTagsForResource",
        "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: Lists all metadata tags attached to an DMS resource, including replication instance, endpoint, subnet group, and migration task.",
    ),
    ("RunFleetAdvisorLsaAnalysis", FLEET_ADVISOR_RETIRED),
];
