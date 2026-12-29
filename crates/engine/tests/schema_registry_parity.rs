#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_engine::inventory::{CompleteCatalog, SchemaRegistry};
use postgres_support::{TestResult, registry};

mod postgres_support;

const OPERATIONS: u32 = 3;

fn operations(catalog: &RuntimeCatalog<'_>) -> Vec<(String, String)> {
    catalog
        .plans()
        .iter()
        .map(|plan| {
            (
                plan.service_name().to_owned(),
                plan.operation_name().to_owned(),
            )
        })
        .collect()
}

#[test]
fn given_complete_catalog_when_registry_built_from_it_then_matches_registry_from_bytes()
-> TestResult {
    let (via_new, bytes) = registry(OPERATIONS, None)?;
    let complete = CompleteCatalog::from_bytes(&bytes)?;
    let via_complete = SchemaRegistry::from_complete(&complete)?;

    assert_eq!(via_complete.digest(), via_new.digest());
    assert_eq!(
        format!("{:?}", via_complete.schemas()),
        format!("{:?}", via_new.schemas())
    );
    let covered = operations(&complete);
    assert_eq!(covered.len(), OPERATIONS as usize);
    assert!(covered.iter().all(|(service, _)| service == "example"));
    Ok(())
}

#[test]
fn given_selected_subset_when_selected_separately_then_digest_matches_and_unknown_service_is_rejected()
-> TestResult {
    let (_, bytes) = registry(OPERATIONS, None)?;
    let complete = CompleteCatalog::from_bytes(&bytes)?;
    let selected =
        RuntimeCatalog::from_bytes(&bytes)?.select_services(&["example:ListThings1".to_owned()])?;

    assert_eq!(selected.source_digest(), complete.source_digest());
    assert_eq!(
        operations(&selected),
        [("example".to_owned(), "ListThings1".to_owned())]
    );
    assert_eq!(complete.plans().len(), OPERATIONS as usize);
    assert!(
        RuntimeCatalog::from_bytes(&bytes)?
            .select_services(&["absent".to_owned()])
            .is_err()
    );
    Ok(())
}
