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

#[cfg(test)]
extern crate self as inventory_read;

#[cfg(test)]
#[allow(
    dead_code,
    reason = "shared PostgreSQL fixtures are used by only some test targets"
)]
#[path = "../tests/postgres_support/mod.rs"]
mod postgres_support;

mod cursor;
mod error;
mod export;
pub mod model;
pub mod native;
pub mod pg;
pub mod progress;
mod query;
mod reader;
mod wire;

pub use cursor::Cursor;
pub use error::{ReadError, StoreError};
pub use export::{ExportMode, ExportOptions, ExportProjection, ExportSummary, read_export_item};
pub use model::StoredResource;
pub use progress::{ScanOutcome, ScanProgress, ServiceWait};
pub use query::{Query, QuerySpec, TagSpec};
pub use reader::{HeaderPage, PageBudget, Reader, ReaderOptions, ResourceHeader, Snapshot};

#[cfg(test)]
mod tests;
