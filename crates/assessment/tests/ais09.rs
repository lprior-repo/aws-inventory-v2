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

#[macro_use]
#[path = "support/checks.rs"]
mod checks;

#[path = "ais09/cancellation.rs"]
mod cancellation;
#[path = "ais09/fixture.rs"]
mod fixture;
#[path = "ais09/observations.rs"]
mod observations;
#[path = "ais09/pinned.rs"]
mod pinned;
#[path = "ais09/requests.rs"]
mod requests;
