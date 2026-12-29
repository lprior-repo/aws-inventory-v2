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

#![forbid(unsafe_code)]

#[macro_use]
#[path = "support/checks.rs"]
mod checks;

#[path = "postgres_writer/mod.rs"]
mod cases;
#[allow(dead_code)]
mod support;
