use anyhow::Result;
use inventory_core::catalog::Catalog;

const BYTES: &[u8] = include_bytes!("../catalog/aws-api.catalog");

pub(super) fn render() -> Result<String> {
    Ok(Catalog::open(BYTES)?.counts()?.render()?)
}
