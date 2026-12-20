//! Public offline portable consumer shared with the desktop binary.
//!
//! The reader and projection are the production sources under `worker/`; this
//! module gives integration consumers access without importing binary-only UI
//! or database modules.

use crate::data::{Estate, Row};
use inventory_assessment::{
    evidence::estate::{EstateDisposition, EstateRecord},
    experience::x05::{
        BoundaryCounts, PortableError, PortablePublication, TagEvidenceVisibility,
        portable_publication_decision,
    },
};
use inventory_core::inventory::ResourceKey;
use inventory_read::model::resource_key;
use std::{path::PathBuf, sync::Arc};

#[path = "worker/projection.rs"]
pub mod projection;
#[path = "worker/portable.rs"]
pub mod reader;

pub use reader::{PortableSnapshot, read};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortableConfig {
    pub input: PathBuf,
    pub catalog: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortableRejection {
    EmptyInput,
    InvalidInput,
    FailedTagEvidence,
    CountMismatch,
}

#[derive(Clone, Debug)]
pub struct PortableReadError {
    pub kind: PortableRejection,
    pub message: String,
}

impl PortableReadError {
    pub fn new(kind: PortableRejection, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(PortableRejection::InvalidInput, message)
    }

    pub fn preserve_view(&self) -> bool {
        self.kind == PortableRejection::EmptyInput
    }
}

impl std::fmt::Display for PortableReadError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for PortableReadError {}

impl From<String> for PortableReadError {
    fn from(message: String) -> Self {
        Self::invalid(message)
    }
}

impl From<PortableError> for PortableReadError {
    fn from(error: PortableError) -> Self {
        let kind = match &error {
            PortableError::CountMismatch => PortableRejection::CountMismatch,
            _ => PortableRejection::InvalidInput,
        };
        Self::new(kind, error.to_string())
    }
}

/// A completely read and validated desktop publication.
///
/// Validation happens before the binary converts this value into its retained
/// `Deployed` state, so external consumers exercise the same publication gate.
pub struct PortableDeployment {
    keys: Vec<ResourceKey>,
    rows: Arc<Vec<Row>>,
    counts: BoundaryCounts,
    records: Arc<Vec<EstateRecord>>,
}

impl PortableDeployment {
    pub fn new(
        rows: Vec<Row>,
        cli: BoundaryCounts,
        tags: TagEvidenceVisibility,
        records: Vec<EstateRecord>,
    ) -> Result<Self, PortableReadError> {
        let mut desktop = BoundaryCounts::default();
        for record in &records {
            let count = match record.disposition {
                EstateDisposition::Deployed => continue,
                EstateDisposition::Excluded => &mut desktop.excluded,
                EstateDisposition::Unknown => &mut desktop.unclassified,
                EstateDisposition::Unreadable => &mut desktop.unreadable,
            };
            *count = count
                .checked_add(1)
                .ok_or_else(|| PortableReadError::invalid("portable desktop count overflow"))?;
        }
        // The deployed denominator comes from the actual consuming rows;
        // every other denominator comes from the actual Estate records.
        desktop.deployed = u64::try_from(rows.len())
            .map_err(|_| PortableReadError::invalid("portable row count overflow"))?;
        match portable_publication_decision(true, cli, desktop, tags) {
            PortablePublication::Replace => {}
            PortablePublication::RejectTagEvidence => {
                return Err(PortableReadError::new(
                    PortableRejection::FailedTagEvidence,
                    "failed tag read visible; portable snapshot rejected",
                ));
            }
            PortablePublication::RejectInvalidInput | PortablePublication::RejectCountMismatch => {
                return Err(PortableReadError::new(
                    PortableRejection::CountMismatch,
                    "desktop and CLI portable counts differ",
                ));
            }
        }

        let mut keys = Vec::new();
        keys.try_reserve_exact(rows.len())
            .map_err(|_| PortableReadError::invalid("could not reserve portable estate keys"))?;
        for row in &rows {
            keys.push(
                resource_key([&row.account, &row.region, &row.kind, &row.id])
                    .map_err(|error| PortableReadError::invalid(error.to_string()))?,
            );
        }
        Ok(Self {
            keys,
            rows: Arc::new(rows),
            counts: desktop,
            records: Arc::new(records),
        })
    }

    pub fn counts(&self) -> BoundaryCounts {
        self.counts
    }

    pub fn rows(&self) -> &[Row] {
        self.rows.as_slice()
    }

    pub fn estate(&self) -> Estate {
        Estate {
            nodes: Arc::clone(&self.rows),
            edges: Vec::new(),
            excluded: self.counts.excluded,
            unclassified: self.counts.unclassified,
            unreadable: self.counts.unreadable,
            records: Arc::clone(&self.records),
            edges_truncated: false,
        }
    }

    /// Splits the validated value for the binary's retained `Deployed` state.
    pub fn into_deployed_parts(self) -> DeployedParts {
        DeployedParts {
            keys: self.keys,
            rows: self.rows,
            counts: self.counts,
            records: self.records,
        }
    }
}

/// The validated publication split for the binary's retained `Deployed` state.
pub struct DeployedParts {
    pub keys: Vec<ResourceKey>,
    pub rows: Arc<Vec<Row>>,
    pub counts: BoundaryCounts,
    pub records: Arc<Vec<EstateRecord>>,
}
