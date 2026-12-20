//! Shared native-export reader for the CLI and the offline desktop experience.
//!
//! The two passes are deliberately explicit: evidence is collected before any
//! row is classified, and callers decide when a completely read selection may
//! replace their current view. No network or database access happens here.

mod decision;

pub use decision::{
    BoundaryCounts, PortablePublication, PortableTagCoverage, TagEvidenceVisibility,
    desktop_counts_match_cli, failed_tag_read_visible, merge_tag_evidence,
    portable_publication_decision, tag_evidence_visibility,
};

use inventory_core::{
    catalog::{Catalog, CatalogError},
    inventory::{AccountId, Kind, Region, ResourceId, TagCoverage},
    record::{ContentHash, Record},
};
use inventory_deployment::{Deployment, Evidence, EvidenceProvenance, Stored};
use inventory_read::{
    model::{ResourceTag, StoredResource, StoredTagObservation},
    read_export_item,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, BufRead, Write},
};

pub fn catalog_digest(bytes: &[u8]) -> String {
    base16ct::lower::encode_string(&Sha256::digest(bytes))
}

#[derive(Debug, Deserialize)]
struct Header {
    artifact: String,
    version: u8,
    projection: String,
    catalog_digest: String,
}

/// The native version-2 records projection. Metadata defaults keep the shared
/// classifier compatible with older minimal rows; desktop conversion requires
/// the complete native metadata before it publishes a resource.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Row {
    pub account: String,
    pub region: String,
    pub kind: String,
    pub id: String,
    pub name: Option<String>,
    pub content_hash: String,
    pub first_seen_ms: i64,
    pub last_changed_ms: i64,
    pub record_cbor_hex: String,
    pub tags: Vec<(String, String)>,
    pub tags_truncated: bool,
    pub tag_observation: Option<WireTagObservation>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct WireTagObservation {
    pub coverage: String,
    pub observed_at_ms: i64,
    pub last_complete_at_ms: Option<i64>,
}

#[derive(Default, Debug, PartialEq, Eq, Serialize)]
pub struct Counts {
    pub deployed: u64,
    pub excluded: u64,
    pub unclassified: u64,
    pub unclassified_kinds: BTreeMap<String, u64>,
    pub unreadable: u64,
    pub unreadable_kinds: BTreeMap<String, u64>,
}

/// Account, Region, kind and id of one export row.
type RowId = [String; 4];

/// Evidence collected by the first pass and rows whose evidence was unreadable.
#[derive(Default)]
pub struct Observed {
    evidence: Evidence,
    unreadable: Vec<RowId>,
}

/// One completely decoded classification input offered to a consuming adapter.
pub struct SelectedRow<'a> {
    pub row: &'a Row,
    pub item: &'a [u8],
    pub deployment: Option<Deployment>,
    pub evidence: EvidenceProvenance,
}

#[derive(Debug, thiserror::Error)]
pub enum PortableError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Catalog(#[from] CatalogError),
    #[error("missing export header")]
    MissingHeader,
    #[error("expected a native version 2 records export")]
    WrongExport,
    #[error("export catalog does not match")]
    CatalogMismatch,
    #[error("inventory row count overflow")]
    CountOverflow,
    #[error("could not reserve portable export storage")]
    AllocationFailed,
    #[error("portable export exceeds the desktop row or byte bound")]
    InputTooLarge,
    #[error("invalid portable row: {0}")]
    InvalidRow(&'static str),
    #[error("desktop and CLI portable counts differ")]
    CountMismatch,
    #[error("portable input was not completely read")]
    IncompleteInput,
}

impl Counts {
    /// Counts one row; `None` means it could not be read.
    fn record(&mut self, kind: &str, deployment: Option<Deployment>) -> Result<(), PortableError> {
        let (total, kinds) = match deployment {
            Some(Deployment::Deployed) => return bump(&mut self.deployed),
            Some(Deployment::Excluded) => return bump(&mut self.excluded),
            Some(Deployment::Unclassified) => {
                (&mut self.unclassified, &mut self.unclassified_kinds)
            }
            None => (&mut self.unreadable, &mut self.unreadable_kinds),
        };
        if let Some(count) = kinds.get_mut(kind) {
            bump(count)?;
        } else {
            kinds.insert(kind.to_owned(), 1);
        }
        bump(total)
    }

    /// Projection used by the command-line consumer.
    pub const fn cli_counts(&self) -> BoundaryCounts {
        BoundaryCounts {
            deployed: self.deployed,
            excluded: self.excluded,
            unclassified: self.unclassified,
            unreadable: self.unreadable,
        }
    }
}

fn bump(count: &mut u64) -> Result<(), PortableError> {
    *count = count.checked_add(1).ok_or(PortableError::CountOverflow)?;
    Ok(())
}

fn for_each_row(
    mut input: impl BufRead,
    digest: &str,
    mut capture: Option<&mut Vec<u8>>,
    mut each: impl FnMut(Row, &[u8]) -> Result<(), PortableError>,
) -> Result<(), PortableError> {
    let header =
        read_export_item::<Header>(&mut input, None)?.ok_or(PortableError::MissingHeader)?;
    if header.artifact != "aws-inventory.native-export"
        || header.version != 2
        || header.projection != "records"
    {
        return Err(PortableError::WrongExport);
    }
    if header.catalog_digest != digest {
        return Err(PortableError::CatalogMismatch);
    }
    while let Some(row) = read_export_item(&mut input, capture.as_deref_mut())? {
        let item: &[u8] = capture.as_ref().map_or(&[], |bytes| bytes.as_slice());
        each(row, item)?;
    }
    Ok(())
}

pub fn record_bytes<'a>(hex: &str, scratch: &'a mut Vec<u8>) -> Result<&'a [u8], PortableError> {
    let len = hex.len() / 2;
    if scratch.capacity() < len {
        scratch
            .try_reserve_exact(len.saturating_sub(scratch.len()))
            .map_err(|_| PortableError::AllocationFailed)?;
    }
    scratch.resize(len, 0);
    base16ct::lower::decode(hex, scratch).map_err(|_| PortableError::InvalidRow("record CBOR hex"))
}

impl Row {
    fn stored<'a>(&'a self, record: &'a [u8]) -> Stored<'a> {
        Stored {
            account: &self.account,
            region: &self.region,
            kind: &self.kind,
            id: &self.id,
            record,
        }
    }

    fn identity(&self) -> [&str; 4] {
        [&self.account, &self.region, &self.kind, &self.id]
    }

    /// Converts the complete native wire row without consulting a database.
    /// Optional sweep routing data absent from the export remains absent.
    pub fn stored_resource(&self) -> Result<StoredResource, PortableError> {
        let mut bytes = Vec::new();
        record_bytes(&self.record_cbor_hex, &mut bytes)?;
        let record = Record::from_bytes(std::mem::take(&mut bytes))
            .map_err(|_| PortableError::InvalidRow("record CBOR"))?;
        let mut hash = [0u8; 32];
        let decoded = base16ct::lower::decode(&self.content_hash, &mut hash)
            .map_err(|_| PortableError::InvalidRow("content hash"))?;
        if decoded.len() != 32 {
            return Err(PortableError::InvalidRow("content hash"));
        }
        let content_hash = ContentHash::from_bytes(hash);
        let key = inventory_core::inventory::ResourceKey {
            account: AccountId::parse(&self.account)
                .map_err(|_| PortableError::InvalidRow("account"))?,
            region: Region::parse(&self.region).map_err(|_| PortableError::InvalidRow("region"))?,
            kind: Kind::parse(&self.kind).map_err(|_| PortableError::InvalidRow("kind"))?,
            id: ResourceId::parse(&self.id).map_err(|_| PortableError::InvalidRow("id"))?,
        };
        let mut tags = Vec::new();
        tags.try_reserve_exact(self.tags.len())
            .map_err(|_| PortableError::AllocationFailed)?;
        tags.extend(self.tags.iter().map(|(key, value)| ResourceTag {
            key: key.clone(),
            value: value.clone(),
        }));
        let tag_observation = self
            .tag_observation
            .as_ref()
            .map(WireTagObservation::stored)
            .transpose()?;
        Ok(StoredResource {
            key,
            name: self.name.clone(),
            content_hash,
            record,
            first_seen_ms: self.first_seen_ms,
            last_changed_ms: self.last_changed_ms,
            tags,
            tags_truncated: self.tags_truncated,
            tag_observation,
        })
    }
}

impl WireTagObservation {
    fn coverage(&self) -> Result<PortableTagCoverage, PortableError> {
        match self.coverage.as_str() {
            "complete" => Ok(PortableTagCoverage::Complete),
            "partial" => Ok(PortableTagCoverage::Partial),
            "failed" => Ok(PortableTagCoverage::Failed),
            "unobserved" => Ok(PortableTagCoverage::Unobserved),
            _ => Err(PortableError::InvalidRow("tag coverage")),
        }
    }

    fn stored(&self) -> Result<StoredTagObservation, PortableError> {
        let coverage = match self.coverage()? {
            PortableTagCoverage::Complete => TagCoverage::Complete,
            PortableTagCoverage::Partial => TagCoverage::Partial,
            PortableTagCoverage::Failed => TagCoverage::Failed,
            PortableTagCoverage::Unobserved => TagCoverage::Unobserved,
        };
        Ok(StoredTagObservation {
            coverage,
            observed_at_ms: self.observed_at_ms,
            last_complete_at_ms: self.last_complete_at_ms,
            sweep_id: String::new(),
            scope_key: None,
        })
    }

    pub fn visibility(&self) -> Result<TagEvidenceVisibility, PortableError> {
        Ok(tag_evidence_visibility(Some(self.coverage()?)))
    }
}

/// Decodes the record only when the shared rule needs its fields; `None`
/// means that the row must be counted as unreadable, not as a negative.
fn classify(
    row: &Row,
    catalog: Catalog<'_>,
    evidence: &Evidence,
    scratch: &mut Vec<u8>,
) -> Option<Deployment> {
    if let Some(deployment) = inventory_deployment::classify_kind(&row.kind) {
        return Some(deployment);
    }
    let bytes = record_bytes(&row.record_cbor_hex, scratch).ok()?;
    inventory_deployment::classify(row.stored(bytes), catalog, evidence).ok()
}

/// First pass: collect only the evidence needed by the shared deployment rule.
pub fn snapshot_evidence(
    input: impl BufRead,
    catalog: Catalog<'_>,
    digest: &str,
) -> Result<Observed, PortableError> {
    let mut observed = Observed::default();
    let mut unreadable = BTreeSet::new();
    let mut scratch = Vec::new();
    for_each_row(input, digest, None, |row, _| {
        if Evidence::observes(&row.kind) {
            let read = record_bytes(&row.record_cbor_hex, &mut scratch)
                .ok()
                .is_some_and(|bytes| {
                    observed
                        .evidence
                        .observe(row.stored(bytes), catalog)
                        .is_ok()
                });
            if !read {
                unreadable.insert([row.account, row.region, row.kind, row.id]);
            }
        }
        Ok(())
    })?;
    observed.unreadable = unreadable.into_iter().collect();
    Ok(observed)
}

/// Second pass: classify every row and offer it to exactly one consumer.
/// The caller controls staging/publication; an error never emits a synthetic
/// successful row or converts unknown evidence into zero.
pub fn select_rows(
    input: impl BufRead,
    catalog: Catalog<'_>,
    observed: &Observed,
    digest: &str,
    mut each: impl FnMut(SelectedRow<'_>) -> Result<(), PortableError>,
) -> Result<Counts, PortableError> {
    let mut counts = Counts::default();
    let mut scratch = Vec::new();
    let mut raw = Vec::new();
    for_each_row(input, digest, Some(&mut raw), |row, item| {
        let deployment = if observed
            .unreadable
            .binary_search_by(|id| id.each_ref().map(String::as_str).cmp(&row.identity()))
            .is_ok()
        {
            None
        } else {
            classify(&row, catalog, &observed.evidence, &mut scratch)
        };
        let evidence =
            if Evidence::observes(&row.kind) || inventory_deployment::needs_evidence(&row.kind) {
                record_bytes(&row.record_cbor_hex, &mut scratch)
                    .map(|bytes| observed.evidence.provenance(row.stored(bytes), catalog))
                    .unwrap_or_default()
            } else {
                EvidenceProvenance::default()
            };
        each(SelectedRow {
            row: &row,
            item,
            deployment,
            evidence,
        })?;
        counts.record(&row.kind, deployment)
    })?;
    Ok(counts)
}

/// CLI adapter helper which retains the original byte-for-byte deployed export.
pub fn write_deployed_rows(
    input: impl BufRead,
    mut output: impl Write,
    catalog: Catalog<'_>,
    observed: &Observed,
    digest: &str,
) -> Result<Counts, PortableError> {
    select_rows(input, catalog, observed, digest, |selected| {
        if selected.deployment == Some(Deployment::Deployed) {
            output.write_all(selected.item)?;
        }
        Ok(())
    })
}
