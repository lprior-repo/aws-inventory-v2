//! Single integration-test binary for this crate. Each former `tests/*.rs` target re-linked the
//! crate's full dependency graph (multi-GB for the sweep/SDK graph); `#[path]` keeps every module
//! resolving its own sub-modules exactly as it did as a crate root.
#[path = "budgets.rs"]
mod budgets;
#[path = "outcomes.rs"]
mod outcomes;
#[path = "plans.rs"]
mod plans;
