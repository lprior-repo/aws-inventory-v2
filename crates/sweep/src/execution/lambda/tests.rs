use super::*;
use crate::consumer_fixture as fixture;
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::record::{FieldId, Key, Record, Value};
use std::collections::BTreeMap;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn lambda_catalog_bytes(operations: &[&str]) -> TestResult<Vec<u8>> {
    Ok(fixture::compile("lambda", "2015-03-31", operations)?.bytes)
}

fn selectors(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

#[test]
fn latest_rows_are_not_versions_and_published_rows_are_retained() -> TestResult {
    let compiled = fixture::compile(
        "lambda",
        "2015-03-31",
        &[
            "ListFunctions",
            "ListVersionsByFunction",
            "ListCapacityProviders",
            "ListFunctionVersionsByCapacityProvider",
        ],
    )?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let field = FieldId::new(
        compiled
            .fields
            .id("FunctionArn")
            .ok_or("FunctionArn absent")?
            .value(),
    )?;
    let row = |arn: &str| -> TestResult<Record> {
        Ok(Record::encode(&Value::Map(BTreeMap::from([(
            Key::Field(field),
            Value::Text(arn.to_owned()),
        )])))?)
    };
    let function = "arn:aws:lambda:us-east-1:123456789012:function:example";
    let versions = catalog
        .lookup("lambda", "ListVersionsByFunction")
        .ok_or("ListVersionsByFunction absent")?;
    for qualifier in ["$LATEST", "$LATEST.PUBLISHED"] {
        let latest = row(&format!("{function}:{qualifier}"))?;
        assert!(version_row(versions.identity(), latest.into())?.is_none());
    }
    let published = row(&format!("{function}:7"))?;
    let retained = version_row(versions.identity(), published.into())?
        .ok_or("published version was dropped")?;
    assert!(matches!(
        retained.root().get_field(field)?,
        Some(ValueRef::Text(arn)) if arn == format!("{function}:7")
    ));
    let listing = catalog
        .lookup("lambda", "ListFunctions")
        .ok_or("ListFunctions absent")?;
    assert!(function_row(listing, row(&format!("{function}:7"))?.into())?.is_none());
    let latest = function_row(listing, row(&format!("{function}:$LATEST"))?.into())?
        .ok_or("latest function row was dropped")?;
    assert!(matches!(
        latest.root().get_field(field)?,
        Some(ValueRef::Text(arn)) if arn == function
    ));
    let capacity = catalog
        .lookup("lambda", "ListFunctionVersionsByCapacityProvider")
        .ok_or("ListFunctionVersionsByCapacityProvider absent")?;
    assert!(
        version_row(
            capacity.identity(),
            row(&format!("{function}:$LATEST"))?.into()
        )?
        .is_none()
    );
    assert!(version_row(capacity.identity(), row(&format!("{function}:9"))?.into())?.is_some());
    Ok(())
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
    assert!(uses_version_evidence(VersionEvidence {
        catalog: &catalog,
        selectors: &selectors(&["lambda:ListFunctions"]),
        bulk,
        resume: false,
        custom_endpoint: false,
        page_limited: false,
    }));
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
        assert!(!uses_version_evidence(VersionEvidence {
            catalog: &catalog,
            selectors: &selectors(selected),
            bulk,
            resume,
            custom_endpoint: endpoint,
            page_limited: page_limit,
        }));
    }
    let resolved_bytes = lambda_catalog_bytes(&["ListFunctions", "ListVersionsByFunction"])?;
    let no_provisioned = RuntimeCatalog::from_bytes(&resolved_bytes)?;
    assert!(!uses_version_evidence(VersionEvidence {
        catalog: &no_provisioned,
        selectors: &selectors(&["lambda:ListFunctions"]),
        bulk: true,
        resume: false,
        custom_endpoint: false,
        page_limited: false,
    }));
    Ok(())
}
