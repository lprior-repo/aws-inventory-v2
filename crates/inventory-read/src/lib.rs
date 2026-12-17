#![forbid(unsafe_code)]
#![deny(unused_must_use)]

#[cfg(test)]
extern crate self as inventory_read;

#[cfg(test)]
#[allow(dead_code)]
#[path = "../tests/postgres_support/mod.rs"]
mod postgres_support;

mod cursor;
mod error;
mod export;
pub mod model;
pub mod native;
pub mod pg;
mod query;
mod reader;
mod wire;

pub use cursor::Cursor;
pub use error::{ReadError, StoreError};
pub use export::{ExportMode, ExportOptions, ExportProjection, ExportSummary, read_export_item};
pub use model::StoredResource;
pub use query::{Query, QuerySpec, TagSpec};
pub use reader::{HeaderPage, PageBudget, Reader, ReaderOptions, ResourceHeader, Snapshot};

#[cfg(test)]
mod tests;
