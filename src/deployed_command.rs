//! `aws-inventory deployed`: copies the export rows the shared deployment rule
//! calls deployed resources and reports how every other row was counted.
//!
//! A record required by the evidence pass or classification rule that cannot
//! be read counts as `unreadable`. A malformed CBOR sequence aborts the run.

use anyhow::{Context, Result, anyhow, ensure};
use inventory_core::catalog::Catalog;
use inventory_deployment::{Deployment, Evidence, Stored};
use inventory_read::read_export_item;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, BufRead, BufReader, BufWriter, Seek, Write},
    path::Path,
};

#[derive(Deserialize)]
struct Header {
    artifact: String,
    version: u8,
    projection: String,
    catalog_digest: String,
}

#[derive(Deserialize)]
struct Row {
    account: String,
    region: String,
    kind: String,
    id: String,
    record_cbor_hex: String,
}

#[derive(Default, Debug, PartialEq, Eq, Serialize)]
pub(super) struct Counts {
    deployed: u64,
    excluded: u64,
    unclassified: u64,
    unclassified_kinds: BTreeMap<String, u64>,
    unreadable: u64,
    unreadable_kinds: BTreeMap<String, u64>,
}

/// Account, Region, kind and id of one export row.
type RowId = [String; 4];

/// The evidence the classification pass reads, and the rows whose evidence
/// could not be read.
#[derive(Default)]
struct Observed {
    evidence: Evidence,
    unreadable: Vec<RowId>,
}

pub(super) fn run(input: &Path, catalog_path: &Path) -> Result<Counts> {
    let bytes = crate::catalog::read_catalog(catalog_path)?;
    let digest = base16ct::lower::encode_string(&Sha256::digest(&bytes));
    let catalog = Catalog::borrow(&bytes)?;
    let mut input = open_export(input)?;
    let observed = snapshot_evidence(&mut input, catalog, &digest)?;
    input.rewind()?;
    write_verified_export(input, io::stdout().lock(), catalog, &observed, &digest)
}

fn open_export(input: &Path) -> Result<BufReader<File>> {
    let file = File::open(input).with_context(|| format!("opening {}", input.display()))?;
    Ok(BufReader::new(file))
}

/// First pass: the VPCs, security groups, roles and key aliases the
/// second pass needs to tell AWS-created resources from the owner's.
fn snapshot_evidence(input: impl BufRead, catalog: Catalog<'_>, digest: &str) -> Result<Observed> {
    let mut observed = Observed::default();
    let mut unreadable = std::collections::BTreeSet::new();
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

fn write_verified_export(
    input: impl BufRead,
    mut output: impl Write,
    catalog: Catalog<'_>,
    observed: &Observed,
    digest: &str,
) -> Result<Counts> {
    let mut spool = tempfile::tempfile().context("opening deployed export staging file")?;
    let mut staged = BufWriter::new(&mut spool);
    let counts = select(input, &mut staged, catalog, observed, digest)?;
    staged.flush()?;
    drop(staged);
    spool.rewind()?;
    io::copy(&mut spool, &mut output)?;
    output.flush()?;
    Ok(counts)
}

fn select(
    input: impl BufRead,
    mut output: impl Write,
    catalog: Catalog<'_>,
    observed: &Observed,
    digest: &str,
) -> Result<Counts> {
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
        if deployment == Some(Deployment::Deployed) {
            output.write_all(item)?;
        }
        counts.record(&row.kind, deployment)
    })?;
    Ok(counts)
}

impl Counts {
    /// Counts one row; `None` means it could not be read.
    fn record(&mut self, kind: &str, deployment: Option<Deployment>) -> Result<()> {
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
}

fn bump(count: &mut u64) -> Result<()> {
    *count = count
        .checked_add(1)
        .context("inventory row count overflow")?;
    Ok(())
}

fn for_each_row(
    mut input: impl BufRead,
    digest: &str,
    mut capture: Option<&mut Vec<u8>>,
    mut each: impl FnMut(Row, &[u8]) -> Result<()>,
) -> Result<()> {
    let header = read_export_item::<Header>(&mut input, None)?.context("missing export header")?;
    ensure!(
        header.artifact == "aws-inventory.native-export"
            && header.version == 2
            && header.projection == "records",
        "expected a native version 2 records export"
    );
    ensure!(
        header.catalog_digest == digest,
        "export catalog does not match"
    );
    while let Some(row) = read_export_item(&mut input, capture.as_deref_mut())? {
        let item: &[u8] = capture.as_ref().map_or(&[], |bytes| bytes.as_slice());
        each(row, item)?;
    }
    Ok(())
}

fn record_bytes<'a>(hex: &str, scratch: &'a mut Vec<u8>) -> Result<&'a [u8]> {
    let len = hex.len() / 2;
    if len > scratch.len() {
        scratch.try_reserve_exact(len.saturating_sub(scratch.len()))?;
        scratch.resize(len, 0);
    }
    base16ct::lower::decode(hex, scratch).map_err(|_| anyhow!("invalid record CBOR hex"))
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
}

/// Decodes the record only when the shared rule needs its fields; `None`
/// when the record cannot be read.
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

#[cfg(test)]
mod tests;
