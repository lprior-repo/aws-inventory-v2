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

#[path = "postgres/admission.rs"]
mod admission;
#[path = "postgres/lifecycle.rs"]
mod lifecycle;
#[path = "postgres/recovery.rs"]
mod recovery;
#[path = "postgres/schema.rs"]
mod schema;
#[cfg(unix)]
#[path = "postgres/socket.rs"]
mod socket;
mod support;
