use super::*;
use catalog_tool::{endpoints, kind_map, overlay, runtime_catalog, smithy};
use std::sync::LazyLock;

const SERVICES: &[(&str, &str, &[&str])] = &[
    (
        "iot",
        "2015-05-28",
        &[
            "ListAuthorizers",
            "ListCACertificates",
            "ListCertificates",
            "ListCertificateProviders",
            "ListCommands",
            "ListFleetMetrics",
            "ListMitigationActions",
            "ListJobTemplates",
            "ListPackages",
            "ListPackageVersions",
            "ListPolicies",
            "ListPolicyVersions",
            "ListAuditSuppressions",
            "ListProvisioningTemplates",
            "ListProvisioningTemplateVersions",
            "ListScheduledAudits",
            "ListStreams",
            "ListTopicRules",
            "ListOTAUpdates",
            "ListJobs",
            "GetJobDocument",
            "DescribeJobTemplate",
            "DescribeProvisioningTemplate",
            "DescribeCertificate",
            "ListThings",
            "DescribeEndpoint",
        ],
    ),
    (
        "iam",
        "2010-05-08",
        &[
            "ListAccountAliases",
            "ListServiceSpecificCredentials",
            "ListGroups",
            "ListGroupPolicies",
            "ListRoles",
            "ListRolePolicies",
            "ListUsers",
            "ListUserPolicies",
            "ListPolicies",
            "ListPolicyVersions",
            "GetGroupPolicy",
            "GetRolePolicy",
            "GetUserPolicy",
            "GetPolicyVersion",
            "CreateServiceSpecificCredential",
            "ResetServiceSpecificCredential",
        ],
    ),
    (
        "kms",
        "2014-11-01",
        &["ListKeys", "ListKeyPolicies", "GetKeyPolicy", "DescribeKey"],
    ),
];
#[derive(Debug)]
struct CatalogCompileError(String);

impl std::fmt::Display for CatalogCompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CatalogCompileError {}

static CATALOG: LazyLock<Result<Vec<u8>, CatalogCompileError>> =
    LazyLock::new(|| compile().map_err(|error| CatalogCompileError(error.to_string())));

pub(super) fn catalog() -> TestResult<RuntimeCatalog<'static>> {
    match &*CATALOG {
        Ok(bytes) => Ok(RuntimeCatalog::from_bytes(bytes)?),
        Err(error) => Err(format!("pinned IoT/IAM/KMS fixture failed: {error}").into()),
    }
}

fn compile() -> TestResult<Vec<u8>> {
    let directory = tempfile::tempdir()?;
    let source = directory.path().join("source");
    let embedded = overlay::embedded()?;
    let policies = SERVICES
        .iter()
        .map(|(service, date, operations)| {
            crate::pinned_model::install(&source.join("models"), service, date, operations)?;
            let policy = embedded
                .iter()
                .find(|policy| policy.service() == *service)
                .ok_or("embedded policy absent")?;
            let selected = operations
                .iter()
                .map(|operation| {
                    let key = overlay::OperationName::new(operation)?;
                    Ok((
                        *operation,
                        policy
                            .operations()
                            .get(&key)
                            .ok_or("embedded operation absent")?
                            .clone(),
                    ))
                })
                .collect::<TestResult<Vec<_>>>()?;
            Ok(overlay::ServiceOverlay::new(service, selected)?)
        })
        .collect::<TestResult<Vec<_>>>()?;
    let checked = overlay::check_policies(
        &source,
        &policies,
        &catalog_tool::classes::DenyList::builtin(),
    )?;
    let fields = smithy::Registry::parse(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/field-ids.txt"
    )))?;
    let base = smithy::build_catalog(&source, &fields, "a1da0bc9d6861a87acff780146319b8a05e48b59")?;
    let kinds = kind_map::embedded(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/cloudcontrol-universal.json"
    )))?;
    Ok(runtime_catalog::augment(
        &base,
        &checked,
        &kinds,
        &endpoints::verified_endpoints(&source)?,
    )?)
}

pub(super) fn plan<'a, 'catalog>(
    catalog: &'a RuntimeCatalog<'catalog>,
    service: &str,
    operation: &str,
) -> TestResult<&'a CallablePlan<'catalog>> {
    catalog
        .lookup(service, operation)
        .ok_or_else(|| format!("missing production plan {service}.{operation}").into())
}
