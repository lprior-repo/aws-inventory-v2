use super::StoreError;
use inventory_core::inventory::ScopeKey;
use std::sync::Arc;
pub(in crate::inventory) mod transitions;
pub(super) use transitions::ownership_scope_bytes;
use transitions::decode_scope;
const MAX_SWEEP_ID: usize = 128;
const MAX_SCOPE_BYTES: usize = 16_384;

pub fn persisted_scope(bytes: &[u8]) -> Result<ScopeKey, StoreError> {
    decode_scope(bytes)
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SweepId(Arc<str>);

impl SweepId {
    pub fn new(value: String) -> Result<Self, StoreError> {
        if value.is_empty()
            || value.len() > MAX_SWEEP_ID
            || value.bytes().any(|byte| byte.is_ascii_control())
        {
            return Err(StoreError::Invalid("sweep identifier exceeds bounds"));
        }
        Ok(Self(Arc::from(value)))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}
