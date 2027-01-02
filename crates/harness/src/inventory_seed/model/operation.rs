use super::{Catalog, Operation, SeedError, SeedOperation, SeedScenario, Service};
pub(in crate::inventory_seed) fn locate<'a>(
    catalog: Catalog<'a>,
    service_name: &str,
    operation_name: &str,
) -> Result<SeedOperation<'a>, SeedError> {
    let service = catalog.service(service_name)?.ok_or(SeedError::Invalid(
        "modeled service is missing from catalog",
    ))?;
    let operation = find_operation(&service, operation_name)?;
    Ok(SeedOperation { service, operation })
}

pub(super) fn prepare<'a>(
    catalog: &Catalog<'a>,
    scenario: &SeedScenario,
) -> Result<Vec<SeedOperation<'a>>, SeedError> {
    use std::collections::{BTreeMap, btree_map::Entry};
    let mut cache = BTreeMap::new();
    scenario
        .steps()
        .iter()
        .map(|step| {
            let key = (step.service.as_str(), step.operation.as_str());
            match cache.entry(key) {
                Entry::Occupied(entry) => Ok(*entry.get()),
                Entry::Vacant(entry) => Ok(*entry.insert(locate(*catalog, key.0, key.1)?)),
            }
        })
        .collect()
}

fn find_operation<'a>(service: &Service<'a>, name: &str) -> Result<Operation<'a>, SeedError> {
    service
        .operations()?
        .try_fold(None, |found, candidate| {
            let resolved_candidate = candidate?;
            if resolved_candidate.name()? == name {
                Ok::<Option<Operation<'a>>, inventory_core::catalog::CatalogError>(Some(
                    resolved_candidate,
                ))
            } else {
                Ok(found)
            }
        })?
        .ok_or(SeedError::Invalid(
            "modeled operation is missing from catalog",
        ))
}
