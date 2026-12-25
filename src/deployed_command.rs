//! `aws-inventory deployed`: copies the export rows the shared deployment rule
//! calls deployed resources and reports how every other row was counted.
//!
//! A record required by the evidence pass or classification rule that cannot
//! be read counts as `unreadable`. A malformed CBOR sequence aborts the run.

#[cfg(test)]
use anyhow::anyhow;
use anyhow::{Context, Result};
use inventory_assessment::experience::x05::{self, Counts, Observed};
use inventory_core::catalog::Catalog;
#[cfg(test)]
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{self, BufRead, BufReader, BufWriter, Seek, Write},
    path::Path,
};

pub fn run(input: &Path, catalog_path: &Path, output: impl Write) -> Result<Counts> {
    let bytes = crate::catalog::read_catalog(catalog_path)?;
    let digest = base16ct::lower::encode_string(&Sha256::digest(&bytes));
    let catalog = Catalog::borrow(&bytes)?;
    let mut input = open_export(input)?;
    let observed = snapshot_evidence(&mut input, catalog, &digest)?;
    input.rewind()?;
    write_verified_export(input, output, catalog, &observed, &digest)
}

fn open_export(input: &Path) -> Result<BufReader<File>> {
    Ok(BufReader::new(crate::catalog::open_regular(input)?))
}

/// First pass: the VPCs, security groups, roles and key aliases the
/// second pass needs to tell AWS-created resources from the owner's.
fn snapshot_evidence(input: impl BufRead, catalog: Catalog<'_>, digest: &str) -> Result<Observed> {
    Ok(x05::snapshot_evidence(input, catalog, digest)?)
}

const MAX_SPOOL_BYTES: u64 = 16 * 1024 * 1024 * 1024;

struct BoundedSpool<'a> {
    file: &'a mut File,
    remaining: u64,
}

impl Write for BoundedSpool<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if u64::try_from(bytes.len()).map_err(io::Error::other)? > self.remaining {
            return Err(io::Error::new(
                io::ErrorKind::FileTooLarge,
                "deployed export exceeds its staging size limit",
            ));
        }
        let written = self.file.write(bytes)?;
        self.remaining = self
            .remaining
            .saturating_sub(u64::try_from(written).map_err(io::Error::other)?);
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

fn write_verified_export(
    input: impl BufRead,
    output: impl Write,
    catalog: Catalog<'_>,
    observed: &Observed,
    digest: &str,
) -> Result<Counts> {
    write_verified_export_bounded(input, output, catalog, observed, digest, MAX_SPOOL_BYTES)
}

fn write_verified_export_bounded(
    input: impl BufRead,
    mut output: impl Write,
    catalog: Catalog<'_>,
    observed: &Observed,
    digest: &str,
    maximum: u64,
) -> Result<Counts> {
    let mut spool = tempfile::tempfile().context("opening deployed export staging file")?;
    let mut staged = BufWriter::new(BoundedSpool {
        file: &mut spool,
        remaining: maximum,
    });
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
    output: impl Write,
    catalog: Catalog<'_>,
    observed: &Observed,
    digest: &str,
) -> Result<Counts> {
    Ok(x05::write_deployed_rows(
        input, output, catalog, observed, digest,
    )?)
}

#[cfg(test)]
fn record_bytes<'a>(hex: &str, scratch: &'a mut Vec<u8>) -> Result<&'a [u8]> {
    Ok(x05::record_bytes(hex, scratch)?)
}

#[cfg(test)]
mod tests;
