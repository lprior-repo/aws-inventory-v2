use anyhow::{Context, Result, ensure};
use std::{fs::File, io::Read, path::Path};

pub(crate) fn read_catalog(path: &Path) -> Result<Vec<u8>> {
    read_bounded(path, inventory_core::catalog::MAX_CATALOG_BYTES)
        .with_context(|| format!("reading catalog {}", path.display()))
}

pub(crate) fn read_bounded(path: &Path, maximum: usize) -> Result<Vec<u8>> {
    let file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let mut bytes = Vec::new();
    file.take(u64::try_from(maximum)?.saturating_add(1))
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= maximum,
        "{} exceeds its {maximum}-byte bound",
        path.display()
    );
    Ok(bytes)
}
