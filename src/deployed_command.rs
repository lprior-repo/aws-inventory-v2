pub mod pure;

use anyhow::{Context, Result};
use inventory_assessment::experience::x05::{Counts, Observed};
use inventory_core::catalog::Catalog;
use pure::{BoundedSpool, SpoolBudget};
use std::{
    fs::File,
    io::{self, BufRead, BufReader, BufWriter, Seek, Write},
    path::Path,
};

pub fn run(input: &Path, catalog_path: &Path, output: impl Write) -> Result<Counts> {
    let bytes = crate::catalog::read_catalog(catalog_path)?;
    let digest = pure::catalog_digest(&bytes);
    let catalog = Catalog::borrow(&bytes)?;
    let mut resolved_input = open_export(input)?;
    let observed = pure::snapshot_evidence(&mut resolved_input, catalog, &digest)?;
    resolved_input.rewind()?;
    write_verified_export(resolved_input, output, catalog, &observed, &digest)
}

fn open_export(input: &Path) -> Result<BufReader<File>> {
    let file = crate::catalog::open_regular(input)
        .with_context(|| format!("opening {}", input.display()))?;
    Ok(BufReader::new(file))
}

fn write_verified_export(
    input: impl BufRead,
    mut output: impl Write,
    catalog: Catalog<'_>,
    observed: &Observed,
    digest: &str,
) -> Result<Counts> {
    const MAX_STAGED_BYTES: u64 = 1 << 30;
    let mut spool = tempfile::tempfile().context("opening deployed export staging file")?;
    let mut staged = BoundedSpool::new(
        BufWriter::new(&mut spool),
        SpoolBudget::new(MAX_STAGED_BYTES),
    );
    let counts = pure::select(input, &mut staged, catalog, observed, digest)?;
    staged.flush()?;
    let (writer, budget) = staged.into_inner();
    drop(writer);
    spool.rewind()?;
    let copied = io::copy(&mut spool, &mut output)?;
    budget.verify_copied(copied)?;
    output.flush()?;
    Ok(counts)
}

#[cfg(test)]
mod tests;
