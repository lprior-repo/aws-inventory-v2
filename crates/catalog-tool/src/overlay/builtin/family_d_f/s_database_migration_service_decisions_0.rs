use super::s_database_migration_service_decisions_1::FLEET_ADVISOR_RETIRED;

pub(super) const ENTRIES: &[(&str, &str)] = &[
    ("BatchStartRecommendations", FLEET_ADVISOR_RETIRED),
    (
        "CreateInstanceProfile",
        "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: Creates the instance profile using the specified parameters.",
    ),
    (
        "DescribeAccountAttributes",
        "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: Lists all of the DMS attributes for a customer account.",
    ),
    (
        "DescribeApplicableIndividualAssessments",
        "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: Provides a list of individual assessments that you can specify for a new premigration assessment run, given one or more parameters.",
    ),
];
