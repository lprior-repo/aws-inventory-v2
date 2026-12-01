#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::error::Error;

use inventory_core::catalog::runtime::RuntimeCatalog;

type TestResult<T> = Result<T, Box<dyn Error>>;
type OperationKey = (String, String);

#[test]
fn dispatch_manifest_exactly_covers_reviewed_runtime_plans() -> TestResult<()> {
    let catalog_path = std::env::var_os("SDK_PARITY_CATALOG")
        .ok_or("set SDK_PARITY_CATALOG to the exact current compiled catalog path")?;
    let catalog_bytes = std::fs::read(catalog_path)?;
    let catalog = RuntimeCatalog::from_bytes(&catalog_bytes)?;
    let catalog_operations: BTreeSet<OperationKey> = catalog
        .plans()
        .iter()
        .map(|plan| {
            (
                String::from(plan.service_name()),
                String::from(plan.operation_name()),
            )
        })
        .collect();
    let manifest_operations = parse_dispatch_manifest(inventory_sdk_services::DISPATCH_MANIFEST)?;
    if catalog_operations != manifest_operations {
        return Err(format!(
            "dispatch manifest differs from reviewed runtime plans: plans={} manifest={}",
            catalog_operations.len(),
            manifest_operations.len()
        )
        .into());
    }
    Ok(())
}

fn parse_dispatch_manifest(contents: &str) -> TestResult<BTreeSet<OperationKey>> {
    let mut lines = contents.lines();
    let header = lines.next().ok_or("dispatch manifest is empty")?;
    if header != "service\toperation\tsdk_crate\tsdk_operation\taccepted_aliases" {
        return Err("dispatch manifest header changed unexpectedly".into());
    }
    lines.try_fold(BTreeSet::new(), |mut operations, line| {
        let mut columns = line.split('\t');
        let service = columns.next().ok_or("manifest row has no service")?;
        let operation = columns.next().ok_or("manifest row has no operation")?;
        let sdk_crate = columns.next().ok_or("manifest row has no SDK crate")?;
        let sdk_operation = columns.next().ok_or("manifest row has no SDK operation")?;
        let _aliases = columns.next().ok_or("manifest row has no alias field")?;
        if columns.next().is_some() || service.is_empty() || operation.is_empty() {
            return Err("manifest row has invalid columns or empty operation key".into());
        }
        if sdk_crate.is_empty() || sdk_operation.is_empty() {
            return Err("manifest row has an empty SDK mapping".into());
        }
        if !operations.insert((String::from(service), String::from(operation))) {
            return Err("dispatch manifest contains a duplicate canonical operation".into());
        }
        Ok(operations)
    })
}
