//! Bounded local control of a prepared inventory worker.
//!
//! Job admission and completion are committed in PostgreSQL before acknowledgement.
//! This queue carries operator jobs, never one message per collected resource.
#![forbid(unsafe_code)]
#![deny(unused_must_use)]

mod auth;
mod client;
mod endpoint;
mod error;
mod model;
mod options;
#[cfg(windows)]
mod pipe;
pub mod protocol;
mod report;
mod server;
#[cfg(test)]
mod sim_tests;
#[cfg(unix)]
mod socket;
mod store;

pub use auth::AuthToken;
pub use client::{Client, ClientOptions};
pub use endpoint::Endpoint;
pub use error::{Error, Result};
pub use model::*;
pub use options::{Options, OptionsSpec};
pub use report::{ConvertedReport, Report, ReportFormat, ReportHeader};
pub use server::{Server, ServerSignals};
pub use store::{Claim, ClaimProgress, ControlStore, Lease};
