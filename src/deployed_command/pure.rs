use anyhow::{Result, anyhow, bail};
use inventory_assessment::experience::x05::{self, Counts, Observed};
use inventory_core::catalog::Catalog;
use sha2::{Digest, Sha256};
use std::io::{self, BufRead, Write};

#[must_use]
pub fn catalog_digest(bytes: &[u8]) -> String {
    base16ct::lower::encode_string(&Sha256::digest(bytes))
}

fn is_sha256_hex(digest: &str) -> bool {
    digest.len() == 64
        && digest
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

pub fn verify_catalog_digest(expected: &str, actual: &str) -> Result<()> {
    if !is_sha256_hex(expected) {
        bail!("invalid expected catalog SHA-256 digest");
    }
    if !is_sha256_hex(actual) {
        bail!("invalid actual catalog SHA-256 digest");
    }
    if expected != actual {
        bail!("catalog digest mismatch");
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpoolBudget {
    limit: u64,
    written: u64,
}

impl SpoolBudget {
    #[must_use]
    pub const fn new(limit: u64) -> Self {
        Self { limit, written: 0 }
    }

    #[must_use]
    pub const fn unlimited() -> Self {
        Self::new(u64::MAX)
    }

    #[must_use]
    pub const fn limit(&self) -> u64 {
        self.limit
    }

    #[must_use]
    pub const fn written(&self) -> u64 {
        self.written
    }

    #[must_use]
    pub const fn remaining(&self) -> u64 {
        self.limit.saturating_sub(self.written)
    }

    pub fn charge(&mut self, bytes: u64) -> Result<u64> {
        let total = self.written.checked_add(bytes).ok_or_else(|| {
            anyhow!(
                "deployed export staging budget exceeded: limit {} bytes",
                self.limit
            )
        })?;
        if total > self.limit {
            bail!(
                "deployed export staging budget exceeded: limit {} bytes",
                self.limit
            );
        }
        self.written = total;
        Ok(self.written)
    }

    pub fn verify_copied(&self, copied: u64) -> Result<()> {
        if copied != self.written {
            bail!(
                "deployed export staging copy mismatch: staged {} bytes, copied {} bytes",
                self.written,
                copied
            );
        }
        Ok(())
    }
}

pub struct BoundedSpool<W> {
    inner: W,
    budget: SpoolBudget,
}

impl<W> BoundedSpool<W> {
    pub fn new(inner: W, budget: SpoolBudget) -> Self {
        Self { inner, budget }
    }

    pub const fn budget(&self) -> SpoolBudget {
        self.budget
    }

    pub fn into_inner(self) -> (W, SpoolBudget) {
        (self.inner, self.budget)
    }
}

impl<W: Write> Write for BoundedSpool<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let requested = u64::try_from(buf.len())
            .map_err(|_| io::Error::other("write chunk length exceeds u64"))?;
        if requested > self.budget.remaining() {
            return Err(io::Error::other(format!(
                "deployed export staging budget exceeded: limit {} bytes",
                self.budget.limit()
            )));
        }
        let written = self.inner.write(buf)?;
        let written_u64 = u64::try_from(written)
            .map_err(|_| io::Error::other("written byte count exceeds u64"))?;
        self.budget.charge(written_u64).map_err(io::Error::other)?;
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

pub fn snapshot_evidence(
    input: impl BufRead,
    catalog: Catalog<'_>,
    digest: &str,
) -> Result<Observed> {
    Ok(x05::snapshot_evidence(input, catalog, digest)?)
}

pub fn select(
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

pub fn filter_deployed_bytes(
    input: &[u8],
    catalog: Catalog<'_>,
    digest: &str,
) -> Result<(Counts, Vec<u8>)> {
    let observed = snapshot_evidence(input, catalog, digest)?;
    const MAX_MEMORY_BYTES: u64 = 64 << 20;
    let mut staged = BoundedSpool::new(
        Vec::new(),
        SpoolBudget::new(MAX_MEMORY_BYTES.min(u64::try_from(input.len())?)),
    );
    let counts = select(input, &mut staged, catalog, &observed, digest)?;
    staged.flush()?;
    let (output, budget) = staged.into_inner();
    let output_len = u64::try_from(output.len())?;
    budget.verify_copied(output_len)?;
    Ok((counts, output))
}

#[cfg(test)]
pub(super) fn record_bytes<'a>(hex: &str, scratch: &'a mut Vec<u8>) -> Result<&'a [u8]> {
    Ok(x05::record_bytes(hex, scratch)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::ensure;

    #[test]
    fn catalog_digest_matches_known_sha256_vectors_and_x05() -> Result<()> {
        ensure!(
            catalog_digest(b"")
                == "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        ensure!(
            catalog_digest(b"abc")
                == "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        ensure!(catalog_digest(b"catalog-bytes") == x05::catalog_digest(b"catalog-bytes"));
        Ok(())
    }

    #[test]
    fn verify_catalog_digest_accepts_matching_and_rejects_invalid_or_mismatched() -> Result<()> {
        let first = catalog_digest(b"catalog-v1");
        let second = catalog_digest(b"catalog-v2");
        verify_catalog_digest(&first, &first)?;
        ensure!(verify_catalog_digest(&first, &second).is_err());
        ensure!(verify_catalog_digest("", &first).is_err());
        ensure!(verify_catalog_digest(&first, "short").is_err());
        ensure!(verify_catalog_digest(&first.to_uppercase(), &first).is_err());
        ensure!(verify_catalog_digest(&first, &first.to_uppercase()).is_err());
        Ok(())
    }

    #[test]
    fn spool_budget_tracks_usage_overflow_and_copy_verification() -> Result<()> {
        let mut budget = SpoolBudget::new(10);
        ensure!(budget.limit() == 10);
        ensure!(budget.written() == 0);
        ensure!(budget.remaining() == 10);
        ensure!(budget.charge(4)? == 4);
        ensure!(budget.remaining() == 6);
        ensure!(budget.charge(6)? == 10);
        ensure!(budget.remaining() == 0);
        ensure!(budget.charge(1).is_err());
        ensure!(budget.written() == 10);
        budget.verify_copied(10)?;
        ensure!(budget.verify_copied(9).is_err());

        let mut unlimited = SpoolBudget::unlimited();
        ensure!(unlimited.charge(1)? == 1);
        ensure!(unlimited.charge(u64::MAX).is_err());
        ensure!(unlimited.written() == 1);
        Ok(())
    }

    #[test]
    fn bounded_spool_enforces_limit_without_partial_overflow_writes() -> Result<()> {
        let mut spool = BoundedSpool::new(Vec::new(), SpoolBudget::new(8));
        spool.write_all(b"abcd")?;
        ensure!(spool.budget().written() == 4);
        ensure!(spool.budget().remaining() == 4);
        spool.write_all(b"efgh")?;
        ensure!(spool.budget().written() == 8);
        ensure!(spool.budget().remaining() == 0);
        ensure!(spool.write_all(b"!").is_err());
        spool.flush()?;
        let (bytes, budget) = spool.into_inner();
        ensure!(bytes == b"abcdefgh");
        ensure!(budget.written() == 8);
        budget.verify_copied(8)?;
        Ok(())
    }
}
