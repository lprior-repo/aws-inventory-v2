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

mod admission;
mod orchestration;
mod parallel;
mod report;
mod runner;
pub mod service;

pub use admission::CredentialRefreshStats;
pub use inventory_fleet_core as core;
pub use orchestration::{AccountRunner, RunFailure, run};
pub use parallel::{ParallelError, run_parallel};
pub use report::{
    AdmissionReport, ApiLatencyPercentiles, FleetReport, ProjectionReport, QuotaReport,
    ServiceLatencyReport, SuccessfulApiLatencyReport, TransportReport,
};
pub use runner::{PgRunner, RunnerOptions};
