use crate::inventory::StoreError;
use inventory_core::inventory::AccountId;

/// A non-nil UUID identifying one coordinator acquisition attempt. Reusing it
/// retries that attempt; a new independent run should generate a new UUID.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FleetOwner(String);

impl FleetOwner {
    pub fn parse(value: &str) -> Result<Self, StoreError> {
        let canonical = value.len() == 36
            && value.bytes().enumerate().all(|(index, byte)| {
                if matches!(index, 8 | 13 | 18 | 23) {
                    byte == b'-'
                } else {
                    byte.is_ascii_hexdigit()
                }
            });
        if !canonical || value.bytes().all(|byte| matches!(byte, b'0' | b'-')) {
            return Err(StoreError::Invalid("fleet owner must be a non-nil UUID"));
        }
        Ok(Self(value.to_ascii_lowercase()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The immutable coordinator fence. Database time and the persisted expiry,
/// rather than the cached expiry in this value, authorize each operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FleetLease {
    pub(super) account: AccountId,
    pub(super) owner: FleetOwner,
    pub(super) epoch: i64,
    pub(super) contract_hash: [u8; 32],
    pub(super) lease_until_ms: i64,
}

impl FleetLease {
    pub fn account(&self) -> &AccountId {
        &self.account
    }

    pub fn owner(&self) -> &FleetOwner {
        &self.owner
    }

    pub fn epoch(&self) -> i64 {
        self.epoch
    }

    pub fn contract_hash(&self) -> &[u8; 32] {
        &self.contract_hash
    }

    pub fn lease_until_ms(&self) -> i64 {
        self.lease_until_ms
    }
}

pub(super) fn interval(lease_ms: i64) -> Result<(), StoreError> {
    if !(30_000..=3_600_000).contains(&lease_ms) {
        return Err(StoreError::Invalid(
            "fleet lease must be between 30 seconds and one hour",
        ));
    }
    Ok(())
}
