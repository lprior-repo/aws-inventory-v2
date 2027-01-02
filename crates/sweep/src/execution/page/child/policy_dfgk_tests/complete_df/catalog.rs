use super::*;
use std::fmt;
use std::sync::LazyLock;

#[derive(Debug)]
struct CatalogError(String);

impl fmt::Display for CatalogError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for CatalogError {}

const SERVICES: &[(&str, &str, &[&str])] = &[
    (
        "deadline",
        "2023-10-12",
        &[
            "ListFarms",
            "ListFleets",
            "ListQueues",
            "ListLimits",
            "ListBudgets",
            "ListStorageProfiles",
            "ListQueueEnvironments",
            "ListQueueFleetAssociations",
            "ListQueueLimitAssociations",
            "ListVolumes",
        ],
    ),
    (
        "evs",
        "2023-07-27",
        &[
            "ListEnvironments",
            "ListEnvironmentHosts",
            "ListEnvironmentConnectors",
            "ListEnvironmentVlans",
        ],
    ),
    (
        "datazone",
        "2018-05-10",
        &["ListDomains", "ListProjectProfiles"],
    ),
    (
        "entityresolution",
        "2018-05-10",
        &[
            "ListIdMappingWorkflows",
            "ListMatchingWorkflows",
            "ListIdMappingJobs",
            "ListMatchingJobs",
        ],
    ),
    (
        "fis",
        "2020-12-01",
        &[
            "ListExperimentTemplates",
            "ListExperiments",
            "ListTargetAccountConfigurations",
            "ListExperimentTargetAccountConfigurations",
        ],
    ),
    (
        "fms",
        "2018-01-01",
        &[
            "GetNotificationChannel",
            "ListResourceSets",
            "ListResourceSetResources",
        ],
    ),
    (
        "frauddetector",
        "2019-11-15",
        &["GetDetectors", "DescribeDetector"],
    ),
    ("secrets-manager", "2017-10-17", &["ListSecrets"]),
];
static CATALOG: LazyLock<Result<Vec<u8>, CatalogError>> =
    LazyLock::new(|| compile().map_err(|error| CatalogError(error.to_string())));

pub(super) fn catalog() -> TestResult<RuntimeCatalog<'static>> {
    match &*CATALOG {
        Ok(bytes) => Ok(RuntimeCatalog::from_bytes(bytes)?),
        Err(error) => Err(format!("pinned D-F production policies failed: {error}").into()),
    }
}

fn compile() -> TestResult<Vec<u8>> {
    crate::execution::test_catalog::compile_services(SERVICES)
}
