#![forbid(unsafe_code)]
#![deny(unused_must_use)]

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
pub use export::{ExportMode, ExportOptions, ExportProjection, ExportSummary};
pub use model::StoredResource;
pub use query::{Query, QuerySpec, TagSpec};
pub use reader::{HeaderPage, PageBudget, Reader, ReaderOptions, ResourceHeader, Snapshot};

#[cfg(test)]
mod tests;
