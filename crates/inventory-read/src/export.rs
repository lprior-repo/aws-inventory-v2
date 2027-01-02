mod byte_budget;
mod checkpoint;
mod files;
mod run;
mod sequence;
pub use sequence::read_export_item;
#[cfg(test)]
mod tests;
mod writer;

use std::path::Path;

use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use crate::{PageBudget, Query, ReadError, Reader};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportMode {
    Snapshot,
    Live,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportProjection {
    Headers,
    Records,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ExportOptions {
    pub mode: ExportMode,
    pub projection: ExportProjection,
    pub page: PageBudget,
    pub max_rows: u64,
    pub max_bytes: u64,
    pub max_record_bytes: usize,
    pub resume: bool,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            mode: ExportMode::Snapshot,
            projection: ExportProjection::Headers,
            page: PageBudget::default(),
            max_rows: 10_000_000,
            max_bytes: 1_099_511_627_776,
            max_record_bytes: 16_777_216,
            resume: false,
        }
    }
}

impl ExportOptions {
    pub fn validate(self) -> Result<Self, ReadError> {
        self.page.validate()?;
        if !(1..=100_000_000).contains(&self.max_rows)
            || !(1_024..=1_099_511_627_776).contains(&self.max_bytes)
            || !(1_024..=33_554_432).contains(&self.max_record_bytes)
        {
            return Err(ReadError::ExportOptions("row, output, or record budget"));
        }
        if self.resume && self.mode != ExportMode::Live {
            return Err(ReadError::ExportOptions(
                "a lost snapshot cannot be resumed",
            ));
        }
        Ok(self)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExportSummary {
    pub rows: u64,
    pub bytes: u64,
    pub sha256: String,
    pub mode: ExportMode,
    pub projection: ExportProjection,
    pub resumed: bool,
    pub contract: String,
    pub catalog_digest: String,
}

impl ExportSummary {
    fn from_observed(
        options: ExportOptions,
        rows: u64,
        bytes: u64,
        sha256: String,
        contract: String,
        catalog_digest: String,
    ) -> Self {
        Self {
            rows,
            bytes,
            sha256,
            mode: options.mode,
            projection: options.projection,
            resumed: options.resume,
            contract,
            catalog_digest,
        }
    }
}

impl Reader {
    pub async fn export(
        &self,
        query: &Query,
        output: &Path,
        options: ExportOptions,
        cancel: &CancellationToken,
    ) -> Result<ExportSummary, ReadError> {
        let options = options.validate()?;
        run::export(self, query, output, &options, cancel).await
    }
}
