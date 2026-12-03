//! Single integration-test binary for this crate. Each former `tests/*.rs` target re-linked the
//! crate's full dependency graph (multi-GB for the sweep/SDK graph); `#[path]` keeps every module
//! resolving its own sub-modules exactly as it did as a crate root.
#[path = "database.rs"]
mod database;
#[path = "native_snapshot_contract.rs"]
mod native_snapshot_contract;
#[path = "scope_freshness.rs"]
mod scope_freshness;
#[path = "tag_consumer_contract.rs"]
mod tag_consumer_contract;
