use std::collections::BTreeSet;

use inventory_core::catalog::runtime::RuntimeCatalog;

use super::common::{TestResult, read_sdk_parity_catalog};

const MANIFEST_HEADER: &str = "service\toperation\tsdk_crate\tsdk_operation\taccepted_aliases";

type OperationKey = (String, String);

struct ManifestRow {
    key: OperationKey,
    sdk_crate: String,
    sdk_operation: String,
    aliases: Vec<String>,
}

#[test]
fn dispatch_manifest_exactly_covers_reviewed_runtime_plans() -> TestResult<()> {
    let catalog_bytes = read_sdk_parity_catalog()?;
    let catalog = RuntimeCatalog::from_bytes(&catalog_bytes)?;
    let mut catalog_operations = BTreeSet::new();
    for plan in catalog.plans() {
        let key = (
            String::from(plan.service().name()?),
            String::from(plan.operation().name()?),
        );
        if !catalog_operations.insert(key.clone()) {
            return Err(format!("runtime catalog contains duplicate plan {key:?}").into());
        }
    }
    let rows = parse_dispatch_manifest(inventory_sdk_services::DISPATCH_MANIFEST)?;
    let manifest_operations: BTreeSet<OperationKey> =
        rows.iter().map(|row| row.key.clone()).collect();
    if catalog_operations != manifest_operations {
        return Err(format!(
            "dispatch manifest differs from reviewed runtime plans: plans={} manifest={}",
            catalog_operations.len(),
            manifest_operations.len()
        )
        .into());
    }
    for row in &rows {
        let (service, operation) = &row.key;
        if !row.sdk_crate.starts_with("aws_sdk_") {
            return Err(
                format!("{service}/{operation}: invalid SDK crate {}", row.sdk_crate).into(),
            );
        }
        if !row.aliases.contains(&row.sdk_operation) {
            return Err(format!(
                "{service}/{operation}: accepted aliases {:?} omit the SDK method {}",
                row.aliases, row.sdk_operation
            )
            .into());
        }
        if !inventory_sdk_services::supports(service, &row.sdk_operation) {
            return Err(format!(
                "{service}/{operation}: generated dispatch does not accept SDK method {}",
                row.sdk_operation
            )
            .into());
        }
    }
    Ok(())
}

fn parse_dispatch_manifest(contents: &str) -> TestResult<Vec<ManifestRow>> {
    let mut lines = contents.lines();
    let header = lines.next().ok_or("dispatch manifest is empty")?;
    if header != MANIFEST_HEADER {
        return Err("dispatch manifest header changed unexpectedly".into());
    }
    let mut rows = Vec::new();
    let mut seen = BTreeSet::new();
    for line in lines {
        let columns: Vec<&str> = line.split('\t').collect();
        let [service, operation, sdk_crate, sdk_operation, aliases] = columns.as_slice() else {
            return Err("manifest row must have exactly five columns".into());
        };
        if [service, operation, sdk_crate, sdk_operation]
            .iter()
            .any(|column| column.is_empty())
        {
            return Err("manifest row has an empty mapping".into());
        }
        let key = (String::from(*service), String::from(*operation));
        if !seen.insert(key.clone()) {
            return Err(
                format!("dispatch manifest contains duplicate row {service}/{operation}").into(),
            );
        }
        rows.push(ManifestRow {
            key,
            sdk_crate: String::from(*sdk_crate),
            sdk_operation: String::from(*sdk_operation),
            aliases: aliases.split('|').map(String::from).collect(),
        });
    }
    Ok(rows)
}
