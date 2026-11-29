#![forbid(unsafe_code)]
#![deny(unused_must_use)]

mod admission;
mod orchestration;
mod parallel;
mod report;
mod runner;
#[cfg(unix)]
pub mod service;

pub use admission::{CredentialGate, GateStats};
pub use inventory_fleet_core as core;
pub use orchestration::{AccountRunner, RunFailure, run};
pub use parallel::{ParallelError, run_parallel};
pub use report::{AdmissionReport, FleetReport, ProjectionReport, QuotaReport, TransportReport};
pub use runner::{PgRunner, RunnerOptions};
