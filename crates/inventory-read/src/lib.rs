#![forbid(unsafe_code)]
#![deny(unused_must_use)]

mod cursor;
mod error;
mod export;
mod query;
mod reader;
mod wire;

pub use cmdb_view::StoredResource;
pub use cursor::Cursor;
pub use error::ReadError;
pub use export::{ExportMode, ExportOptions, ExportProjection, ExportSummary};
pub use query::{Query, QuerySpec, TagSpec};
pub use reader::{HeaderPage, PageBudget, Reader, ReaderOptions, ResourceHeader, Snapshot};

#[cfg(test)]
mod tests;
