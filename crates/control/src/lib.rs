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
pub use model::{
    Contract, Event, Id, Job, JobState, MAX_FRAME_BYTES, MAX_PAGE, PROTOCOL_VERSION,
    PROTOCOL_VERSION_BYTE, Request, Response, ServiceName, Status,
};
pub use options::{Options, OptionsSpec};
pub use report::{ConvertedReport, Report, ReportFormat, ReportHeader};
pub use server::{Server, ServerSignals};
pub use store::{Claim, ClaimProgress, ControlStore, Lease};
