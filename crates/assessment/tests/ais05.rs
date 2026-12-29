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

#[path = "ais05/authority.rs"]
mod authority;
#[path = "ais05/behavior.rs"]
mod behavior;
#[path = "ais05/budget.rs"]
mod budget;
#[path = "ais05/corruption.rs"]
mod corruption;
#[path = "ais05/grants.rs"]
mod grants;
#[path = "ais05/properties.rs"]
mod properties;
#[path = "ais05/support.rs"]
pub mod support;
#[path = "ais05/traversal.rs"]
mod traversal;
