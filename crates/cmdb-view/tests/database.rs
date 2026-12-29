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

#[path = "database/graph_live.rs"]
mod graph_live;
#[path = "database/parity.rs"]
mod parity;
#[path = "database/postgres.rs"]
mod postgres;
#[path = "database/postgres_freshness.rs"]
mod postgres_freshness;
#[expect(
    dead_code,
    reason = "view tests use the shared PostgreSQL fixture without its padded record writers"
)]
#[path = "../../inventory-read/tests/postgres_support/mod.rs"]
mod postgres_support;
#[cfg(feature = "native-graph-integration")]
#[path = "database/tag_graph_live.rs"]
mod tag_graph_live;
