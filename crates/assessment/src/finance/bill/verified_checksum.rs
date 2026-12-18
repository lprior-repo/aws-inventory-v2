#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct VerifiedShardChecksum([u8; 32]);

impl VerifiedShardChecksum {
    pub(crate) const fn after_manifest_match(checksum: [u8; 32]) -> Self {
        Self(checksum)
    }

    pub(crate) const fn checksum(self) -> [u8; 32] {
        self.0
    }
}
