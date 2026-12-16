use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_fleet_core::Partition;

use super::compatibility::compatible;

#[derive(Debug, PartialEq, Eq)]
pub struct SnapshotIdentity<'a> {
    pub partition: Partition,
    pub catalog_digest: &'a [u8; 32],
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error(
    "incompatible snapshot: major {major}, partition match: {partition_matches}, catalog match: {catalog_matches}"
)]
pub struct IdentityMismatch {
    pub major: u16,
    pub partition_matches: bool,
    pub catalog_matches: bool,
}

impl<'a> SnapshotIdentity<'a> {
    pub fn for_catalog(partition: Partition, catalog: &'a RuntimeCatalog<'_>) -> Self {
        Self {
            partition,
            catalog_digest: catalog.source_digest(),
        }
    }

    pub fn open<T>(
        &self,
        major: u16,
        observed: &SnapshotIdentity<'_>,
        read_payload: impl FnOnce() -> T,
    ) -> Result<T, IdentityMismatch> {
        let partition_matches = self.partition == observed.partition;
        let catalog_matches = self.catalog_digest == observed.catalog_digest;
        if !compatible(major, partition_matches, catalog_matches) {
            return Err(IdentityMismatch {
                major,
                partition_matches,
                catalog_matches,
            });
        }
        Ok(read_payload())
    }
}

#[cfg(kani)]
mod proofs;
