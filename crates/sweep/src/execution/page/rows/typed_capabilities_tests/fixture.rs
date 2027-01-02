use super::*;
use std::sync::LazyLock;

#[derive(Clone, Debug)]
struct CatalogError(String);

impl std::fmt::Display for CatalogError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for CatalogError {}

static CATALOG: LazyLock<Result<Vec<u8>, CatalogError>> =
    LazyLock::new(|| compile().map_err(|error| CatalogError(error.to_string())));

pub(super) fn bytes() -> TestResult<&'static [u8]> {
    CATALOG
        .as_ref()
        .map(Vec::as_slice)
        .map_err(|error| error.clone().into())
}

fn compile() -> TestResult<Vec<u8>> {
    crate::execution::test_catalog::compile_services(&[
        (
            "evs",
            "2023-07-27",
            &["ListEnvironments", "ListEnvironmentVlans"][..],
        ),
        (
            "qconnect",
            "2020-10-19",
            &["ListAssistants", "ListAIPrompts", "ListAIPromptVersions"][..],
        ),
        (
            "s3tables",
            "2018-05-10",
            &["ListTableBuckets", "ListNamespaces"][..],
        ),
        ("securitylake", "2018-05-10", &["ListDataLakes"][..]),
    ])
}
