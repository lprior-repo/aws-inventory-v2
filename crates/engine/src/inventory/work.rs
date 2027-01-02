use super::{MAX_BINDING_BYTES, MAX_TOKEN_BYTES, PageCommit, StoreError};
use inventory_core::inventory::{ResourceId, ResourceKey, ScopeKey};
use std::sync::Arc;

mod continuation_deadline;
pub(in crate::inventory) mod transitions;
use transitions::decode_scope;
pub use transitions::ownership_scope_bytes;
pub(super) use transitions::{decode_resource, resource_bytes};

const MAX_SWEEP_ID: usize = 128;

#[derive(Debug, thiserror::Error)]
pub enum WorkContextError {
    #[error("schema or stored data is invalid: work discovery context exceeds bounds")]
    ExceedsBounds,
    #[error("schema or stored data is invalid: invalid work discovery context")]
    InvalidContext,
    #[error("schema or stored data is invalid: invalid work discovery context digest")]
    InvalidContextDigest,
    #[error("schema or stored data is invalid: work discovery context digest mismatch")]
    ContextDigestMismatch,
}

pub fn persisted_scope(bytes: &[u8]) -> Result<ScopeKey, StoreError> {
    decode_scope(bytes).map_err(StoreError::from)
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

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug)]
pub struct WorkSpec {
    sweep: SweepId,
    scope: ScopeKey,
    pub(in crate::inventory) token: Option<Vec<u8>>,
    pub(in crate::inventory) bindings: Vec<u8>,
    pub(in crate::inventory) context: bytes::Bytes,
    pub(in crate::inventory) scope_member: Option<ResourceId>,
    pub(in crate::inventory) region_unavailable: bool,
    early_start: bool,
}

impl WorkSpec {
    pub const REGION_UNAVAILABLE_DETAIL: &str =
        "AWS service has no reviewed endpoint in this Region";

    pub fn new(
        sweep: SweepId,
        scope: ScopeKey,
        token: Option<Vec<u8>>,
        bindings: Vec<u8>,
    ) -> Result<Self, StoreError> {
        if token
            .as_ref()
            .is_some_and(|value| value.len() > MAX_TOKEN_BYTES)
            || bindings.len() > MAX_BINDING_BYTES
        {
            return Err(StoreError::Invalid("work token or bindings exceed bounds"));
        }
        let inner_bindings = if bindings.is_empty() {
            use inventory_core::record::{Record as CoreRecord, Value as CoreValue};
            let empty = CoreRecord::encode(&CoreValue::Map(std::collections::BTreeMap::new()))?;
            empty.into_bytes()
        } else {
            bindings
        };
        Ok(Self {
            sweep,
            scope,
            token,
            bindings: inner_bindings,
            context: bytes::Bytes::new(),
            scope_member: None,
            region_unavailable: false,
            early_start: false,
        })
    }

    pub fn prioritize_cold_start(&mut self) {
        self.early_start = true;
    }

    pub(super) fn early_start(&self) -> bool {
        self.early_start
    }

    pub fn mark_scope_member(&mut self, member: ResourceId) {
        self.scope_member = Some(member);
    }

    pub fn mark_region_unavailable(&mut self) {
        self.region_unavailable = true;
    }

    pub fn is_region_unavailable(&self) -> bool {
        self.region_unavailable
    }

    pub fn with_context(self, context: Vec<u8>) -> Result<Self, StoreError> {
        self.with_shared_context(context.into())
    }

    pub fn with_shared_context(mut self, context: bytes::Bytes) -> Result<Self, StoreError> {
        if context.len() > 1_048_576 {
            return Err(StoreError::Invalid("work discovery context exceeds bounds"));
        }
        self.context = context;
        Ok(self)
    }

    pub(super) fn validate_context(&self) -> Result<(), WorkContextError> {
        if self.context.len() > 1_048_576 {
            return Err(WorkContextError::ExceedsBounds);
        }
        let digest = if self.context.is_empty() {
            None
        } else {
            let context = inventory_core::inventory::DiscoveryContext::decode(&self.context)
                .map_err(|_| WorkContextError::InvalidContext)?;
            Some(
                context
                    .discriminator()
                    .map_err(|_| WorkContextError::InvalidContextDigest)?,
            )
        };
        if self.scope.context() != digest {
            return Err(WorkContextError::ContextDigestMismatch);
        }
        Ok(())
    }

    pub fn sweep(&self) -> &SweepId {
        &self.sweep
    }
    pub fn scope(&self) -> &ScopeKey {
        &self.scope
    }
    pub fn token(&self) -> Option<&[u8]> {
        self.token.as_deref()
    }
    pub fn bindings(&self) -> &[u8] {
        &self.bindings
    }
}

#[derive(Debug)]
pub(crate) struct LeasePayload {
    scope: ScopeKey,
    bindings: Vec<u8>,
    context: bytes::Bytes,
}

impl LeasePayload {
    pub(crate) fn shared(scope: ScopeKey, bindings: Vec<u8>, context: Vec<u8>) -> Arc<Self> {
        Self::from_shared_context(scope, bindings, context.into())
    }

    pub(crate) fn from_shared_context(
        scope: ScopeKey,
        bindings: Vec<u8>,
        context: bytes::Bytes,
    ) -> Arc<Self> {
        Arc::new(Self {
            scope,
            bindings,
            context,
        })
    }
}

#[derive(Clone, Debug)]
pub struct WorkLease {
    pub(crate) sweep: SweepId,
    pub(crate) payload: Arc<LeasePayload>,
    pub(crate) generation: i64,
    pub(crate) token: Option<Arc<[u8]>>,
    pub(crate) lease_until_ms: i64,
    pub(crate) pending_work: Option<u64>,
    pub(crate) coordinator: Option<std::sync::Arc<super::FleetLease>>,
}

impl WorkLease {
    #[must_use]
    pub fn sweep(&self) -> &SweepId {
        &self.sweep
    }
    #[must_use]
    pub fn scope(&self) -> &ScopeKey {
        &self.payload.scope
    }
    #[must_use]
    pub fn generation(&self) -> i64 {
        self.generation
    }
    #[must_use]
    pub fn token(&self) -> Option<&[u8]> {
        self.token.as_deref()
    }
    #[must_use]
    pub fn bindings(&self) -> &[u8] {
        &self.payload.bindings
    }
    #[must_use]
    pub fn context(&self) -> &[u8] {
        &self.payload.context
    }
    #[must_use]
    pub fn pending_work(&self) -> Option<u64> {
        self.pending_work
    }
    #[must_use]
    pub fn provisional_continuation(&self, token: Vec<u8>) -> Self {
        Self {
            token: Some(token.into()),
            pending_work: None,
            ..self.clone()
        }
    }
    pub(crate) fn continued(self, token: Option<Vec<u8>>, lease_until_ms: i64) -> Self {
        Self {
            token: token.map(Arc::from),
            lease_until_ms,
            pending_work: None,
            ..self
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChangeStats {
    pub resources_inserted: u64,
    pub resources_changed: u64,
    pub resources_deleted: u64,
    pub edges_changed: u64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SweepSummary {
    pub complete_scopes: u64,
    pub partial_scopes: u64,
    pub inaccessible_scopes: u64,
    pub unsupported_scopes: u64,
    pub failed_scopes: u64,
    pub unobserved_scopes: u64,
    pub resources_observed: u64,
    pub work_pending: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitResult {
    pub stats: ChangeStats,
    pub next_generation: Option<i64>,
    pub repeated_token: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingProjection {
    pub key: Option<ResourceKey>,
    pub revision: i64,
    pub deleted: bool,
    pub full_rebuild: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectionAck {
    pub key: Option<ResourceKey>,
    pub revision: i64,
}

impl ProjectionAck {
    pub fn new(key: ResourceKey, revision: i64) -> Result<Self, StoreError> {
        Self::checked(Some(key), revision)
    }
    pub fn full_rebuild(revision: i64) -> Result<Self, StoreError> {
        Self::checked(None, revision)
    }
    fn checked(key: Option<ResourceKey>, revision: i64) -> Result<Self, StoreError> {
        if revision < 1 {
            return Err(StoreError::Invalid("projection revision must be positive"));
        }
        Ok(Self { key, revision })
    }
}

pub(crate) fn keep_interval(lease_ms: i64) -> Result<i64, StoreError> {
    if lease_ms < 1 {
        return Err(StoreError::Invalid("invalid lease interval"));
    }
    Ok(lease_ms)
}

pub(crate) fn kept_until(page: &PageCommit, lease_ms: i64) -> Result<i64, StoreError> {
    kept_until_from(page, lease_ms, page.lease.lease_until_ms)
}

pub(crate) fn kept_until_from(
    page: &PageCommit,
    lease_ms: i64,
    current_lease_until_ms: i64,
) -> Result<i64, StoreError> {
    continuation_deadline::continuation_deadline(
        page.observed_at_ms,
        lease_ms,
        current_lease_until_ms,
    )
    .ok_or(StoreError::Invalid("lease interval overflow"))
}

#[cfg(test)]
mod lease_tests;
#[cfg(test)]
mod work_context_error_tests {
    use super::WorkContextError;

    #[test]
    fn exceeds_bounds_and_invalid_context_are_distinct() {
        assert!(matches!(WorkContextError::ExceedsBounds, WorkContextError::ExceedsBounds));
        assert!(matches!(WorkContextError::InvalidContext, WorkContextError::InvalidContext));
        assert!(!matches!(WorkContextError::ExceedsBounds, WorkContextError::InvalidContext));
        assert_eq!(
            WorkContextError::ExceedsBounds.to_string(),
            "schema or stored data is invalid: work discovery context exceeds bounds"
        );
        assert_eq!(
            WorkContextError::InvalidContext.to_string(),
            "schema or stored data is invalid: invalid work discovery context"
        );
        assert_eq!(
            WorkContextError::InvalidContextDigest.to_string(),
            "schema or stored data is invalid: invalid work discovery context digest"
        );
        assert_eq!(
            WorkContextError::ContextDigestMismatch.to_string(),
            "schema or stored data is invalid: work discovery context digest mismatch"
        );
    }
}
