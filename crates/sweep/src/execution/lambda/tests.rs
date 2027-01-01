use super::*;
use crate::consumer_fixture as fixture;
use inventory_core::catalog::runtime::RuntimeCatalog;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn lambda_catalog_bytes(operations: &[&str]) -> TestResult<Vec<u8>> {
    Ok(fixture::compile("lambda", "2015-03-31", operations)?.bytes)
}

fn selectors(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

#[test]
fn listed_version_bulk_selection_preserves_explicit_and_legacy_paths() -> TestResult {
    let bytes = lambda_catalog_bytes(&[
        "ListFunctions",
        "ListVersionsByFunction",
        "ListAliases",
        "ListProvisionedConcurrencyConfigs",
        "ListFunctionEventInvokeConfigs",
        "ListFunctionUrlConfigs",
    ])?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    assert!(
        bulk_version_field(&catalog, &selectors(&["lambda:ListVersionsByFunction"]))?.is_none()
    );
    assert!(bulk_version_field(&catalog, &selectors(&["lambda:ListFunctions"]))?.is_some());
    assert!(bulk_version_field(&catalog, &[])?.is_some());
    let resolved_bytes = lambda_catalog_bytes(&["ListFunctions"])?;
    let without_versions = RuntimeCatalog::from_bytes(&resolved_bytes)?;
    assert!(bulk_version_field(&without_versions, &[])?.is_none());
    assert!(
        bulk_version_field(&without_versions, &selectors(&["lambda:ListFunctions"]))?.is_some()
    );
    Ok(())
}

#[test]
fn provisioned_coverage_is_enabled_only_for_complete_fresh_default_endpoint_runs() -> TestResult {
    let bytes = lambda_catalog_bytes(&[
        "ListFunctions",
        "ListVersionsByFunction",
        "ListProvisionedConcurrencyConfigs",
    ])?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let bulk = bulk_version_field(&catalog, &selectors(&["lambda:ListFunctions"]))?.is_some();
    assert!(uses_version_evidence(
        &catalog,
        &selectors(&["lambda:ListFunctions"]),
        bulk,
        false,
        false,
        false,
    ));
    for (selected, resume, endpoint, page_limit) in [
        (
            &["lambda:ListProvisionedConcurrencyConfigs"][..],
            false,
            false,
            false,
        ),
        (&["lambda:ListFunctions"][..], true, false, false),
        (&["lambda:ListFunctions"][..], false, true, false),
        (&["lambda:ListFunctions"][..], false, false, true),
    ] {
        assert!(!uses_version_evidence(
            &catalog,
            &selectors(selected),
            bulk,
            resume,
            endpoint,
            page_limit,
        ));
    }
    let resolved_bytes = lambda_catalog_bytes(&["ListFunctions", "ListVersionsByFunction"])?;
    let no_provisioned = RuntimeCatalog::from_bytes(&resolved_bytes)?;
    assert!(!uses_version_evidence(
        &no_provisioned,
        &selectors(&["lambda:ListFunctions"]),
        true,
        false,
        false,
        false,
    ));
    Ok(())
}
