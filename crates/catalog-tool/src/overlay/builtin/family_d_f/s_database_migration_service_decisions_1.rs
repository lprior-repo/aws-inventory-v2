pub(super) const FLEET_ADVISOR_RETIRED: &str = "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: End of support notice: On May 20, 2026, Amazon Web Services will end support for Amazon Web Services DMS Fleet Advisor;.";
pub(super) const SCHEMA_EXPORT_URL_NOT_SECRET_FREE: &str = "Whole SchemaConversionRequest output includes ExportSqlDetails.ObjectURL for exported DDL archives; the model does not guarantee a secret-free URL. Selected-field projection cannot authorize the whole response.";

pub(super) const ENTRIES: &[(&str, &str)] = &[
    ("DescribeFleetAdvisorCollectors", FLEET_ADVISOR_RETIRED),
    ("DescribeFleetAdvisorDatabases", FLEET_ADVISOR_RETIRED),
    (
        "DescribeEndpointTypes",
        "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: Returns information about the type of endpoints available.",
    ),
    (
        "DescribeEngineVersions",
        "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: Returns information about the replication instance versions used in the project.",
    ),
    (
        "DescribeEventCategories",
        "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: Lists categories for all event source types, or, if specified, for a specified source type.",
    ),
    (
        "DescribeEvents",
        "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: Lists events for a given source identifier and source type.",
    ),
    (
        "DescribeExtensionPackAssociations",
        SCHEMA_EXPORT_URL_NOT_SECRET_FREE,
    ),
    ("DescribeFleetAdvisorLsaAnalysis", FLEET_ADVISOR_RETIRED),
    (
        "DescribeFleetAdvisorSchemaObjectSummary",
        FLEET_ADVISOR_RETIRED,
    ),
    ("DescribeFleetAdvisorSchemas", FLEET_ADVISOR_RETIRED),
    (
        "DescribeMetadataModelAssessments",
        SCHEMA_EXPORT_URL_NOT_SECRET_FREE,
    ),
    (
        "DescribeMetadataModelConversions",
        SCHEMA_EXPORT_URL_NOT_SECRET_FREE,
    ),
    (
        "DescribeMetadataModelCreations",
        SCHEMA_EXPORT_URL_NOT_SECRET_FREE,
    ),
    (
        "DescribeMetadataModelExportsAsScript",
        SCHEMA_EXPORT_URL_NOT_SECRET_FREE,
    ),
    (
        "DescribeMetadataModelExportsToTarget",
        SCHEMA_EXPORT_URL_NOT_SECRET_FREE,
    ),
    (
        "DescribeMetadataModelImports",
        SCHEMA_EXPORT_URL_NOT_SECRET_FREE,
    ),
    (
        "DescribeOrderableReplicationInstances",
        "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: Returns information about the replication instance types that can be created in the specified region.",
    ),
    ("DescribeRecommendationLimitations", FLEET_ADVISOR_RETIRED),
    ("DescribeRecommendations", FLEET_ADVISOR_RETIRED),
    (
        "DescribeReplicationTaskAssessmentResults",
        "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: Returns the task assessment results from the Amazon S3 bucket that DMS creates in your Amazon Web Services account.",
    ),
];
