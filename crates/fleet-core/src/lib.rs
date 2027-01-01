#![cfg_attr(
    test,
    allow(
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
        clippy::todo,
        clippy::unimplemented,
        clippy::dbg_macro,
        reason = "tests are checked for behavior separately from production lint policy"
    )
)]
#![forbid(unsafe_code)]
#![deny(unused_must_use)]

mod bounds;
mod budget;
mod credential;
mod error;
mod host;
mod outcome;
mod plan;
mod shard;

pub use bounds::{MAX_ACCOUNTS, MAX_PLAN_BYTES, MAX_REGIONS, PLAN_VERSION};
pub use budget::{Budget, BudgetSpec, PageMemory};
pub use credential::{CredentialSpec, Partition};
pub use error::{Error, Result};
pub use host::{
    FALLBACK_PAGE_MEMORY, Host, HostMemory, MemoryReadings, MemorySource, Parallelism,
    machine_parallelism, resolve_account_workers,
};
pub use outcome::{
    AccountOutcome, AccountReport, FleetCounters, FleetTotals, IncompleteScopes, Outcome,
};
pub use plan::{FleetPlan, PlanSpec, Target, TargetId, TargetSpec};
pub use shard::Shard;
