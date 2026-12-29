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

#[path = "database.rs"]
mod database;
#[path = "native_snapshot_contract.rs"]
mod native_snapshot_contract;
#[path = "scope_freshness.rs"]
mod scope_freshness;
#[path = "tag_consumer_contract.rs"]
mod tag_consumer_contract;
