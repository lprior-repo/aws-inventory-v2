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

#[path = "postgres_support/catalog_store.rs"]
mod catalog_store;
#[path = "postgres_support/pages.rs"]
pub(super) mod pages;
pub(super) mod postgres_support;

#[path = "postgres_page/authority_pages.rs"]
mod authority_pages;
#[path = "postgres_page/exclusions.rs"]
mod exclusions;
#[path = "postgres_page/facet_load.rs"]
mod facet_load;
#[path = "postgres_page/facets.rs"]
mod facets;
#[path = "postgres_page/grouped_persistence.rs"]
mod grouped_persistence;
#[path = "postgres_page/locking.rs"]
mod locking;
#[cfg(feature = "memory-shadow")]
#[path = "postgres_page/memory_shadow.rs"]
mod memory_shadow;
#[path = "postgres_page/retirement.rs"]
mod retirement;
#[path = "postgres_page/scalars.rs"]
mod scalars;
#[path = "postgres_page/scale.rs"]
mod scale;
#[path = "postgres_page/tags.rs"]
mod tags;
#[path = "postgres_page/transactions.rs"]
mod transactions;

use postgres_support::{TestResult, registry};

#[path = "postgres_page/write_probe.rs"]
mod write_probe;

fn verify<T: std::fmt::Debug + PartialEq>(actual: T, expected: T) -> TestResult {
    if actual != expected {
        return Err(format!("expected {expected:?}, got {actual:?}").into());
    }
    Ok(())
}
