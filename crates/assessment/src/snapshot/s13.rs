mod child_budget;
mod decision;
mod lease;
mod manifest;
#[cfg(kani)]
mod proofs;
mod transition;

use inventory_core::inventory::ScopeKey;
use std::collections::{BTreeMap, BTreeSet};

pub use child_budget::{
    PageCommitError, PageStaging, StagedPage, commit, commit_charged_page,
    commit_staged_charged_page, commit_with_children, commit_with_children_qualified,
    prepare_page_staging,
};
pub use decision::{Claim, Committed, MAX_TOKEN_BYTES, Outcome};
pub use lease::{release, release_source, renew, renew_source};
pub use transition::{
    claim, claim_source, claimable, settle_complete, settle_complete_source, settle_partial,
    settle_partial_source,
};

pub const MAX_SWEEP_BYTES: usize = 128;
pub const MAX_SCOPE_BYTES: usize = 16_384;
pub const MAX_BINDINGS_BYTES: usize = 1_048_576;
pub const MAX_CONTEXT_BYTES: usize = 1_048_576;

const DEFAULT_QUEUE_BYTES: usize = 536_870_912 / 3;
const MAX_INCOMING_CHILD_BYTES: usize = 67_108_864;
const DIGEST_BYTES: usize = std::mem::size_of::<[u8; 32]>();
const RETAINED_CAPACITY_FACTOR: usize = 2;

type Scopes = BTreeMap<ScopeAddress, ScopeState>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScopeAddress {
    source: Option<super::s15::SourceObservationKey>,
    scope: Vec<u8>,
}

impl PartialOrd for ScopeAddress {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ScopeAddress {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        compare_source(self.source.as_ref(), other.source.as_ref())
            .then_with(|| self.scope.cmp(&other.scope))
    }
}

fn compare_source(
    left: Option<&super::s15::SourceObservationKey>,
    right: Option<&super::s15::SourceObservationKey>,
) -> std::cmp::Ordering {
    match (left, right) {
        (None, None) => std::cmp::Ordering::Equal,
        (None, Some(_)) => std::cmp::Ordering::Less,
        (Some(_), None) => std::cmp::Ordering::Greater,
        (Some(present_left), Some(present_right)) => present_left.cmp(present_right),
    }
}

impl ScopeAddress {
    fn matches(&self, source: Option<&super::s15::SourceObservationKey>, scope: &[u8]) -> bool {
        self.source.as_ref() == source && self.scope == scope
    }

    #[must_use]
    pub fn source(&self) -> Option<&super::s15::SourceObservationKey> {
        self.source.as_ref()
    }

    #[must_use]
    pub fn scope_bytes(&self) -> &[u8] {
        &self.scope
    }

    pub(super) fn source_bytes(&self) -> Result<usize, SweepError> {
        let Some(source) = &self.source else {
            return Ok(0);
        };
        let bytes = [
            source.resource().account.as_str().len(),
            source.resource().region.as_str().len(),
            source.resource().kind.as_str().len(),
            source.resource().id.as_str().len(),
            std::mem::size_of::<[u8; 32]>(),
            std::mem::size_of::<[u32; 5]>(),
            std::mem::size_of::<u8>(),
        ]
        .into_iter()
        .try_fold(0usize, |total, length| total.checked_add(length))
        .ok_or(SweepError::IdentityBytes)?;
        (bytes <= MAX_SCOPE_BYTES)
            .then_some(bytes)
            .ok_or(SweepError::IdentityBytes)
    }

    fn logical_bytes(&self) -> Result<usize, SweepError> {
        self.source_bytes()?
            .checked_add(self.scope.len())
            .filter(|&bytes| bytes <= MAX_SCOPE_BYTES)
            .ok_or(SweepError::IdentityBytes)
    }
}

#[derive(Debug)]
pub struct QueueState<'a> {
    sweep: &'a [u8],
    catalog: Option<[u8; 32]>,
    page_pool: Option<super::s14::PageAdmission>,
    max_scopes: usize,
    max_tokens: usize,
    max_bytes: usize,
    tokens: usize,
    bytes: usize,
    inactive: usize,
    scopes: Scopes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueueLimits {
    pub max_scopes: usize,
    pub max_tokens: usize,
    pub max_bytes: usize,
}

impl QueueLimits {
    #[must_use]
    pub const fn new(max_scopes: usize, max_tokens: usize, max_bytes: usize) -> Self {
        Self {
            max_scopes,
            max_tokens,
            max_bytes,
        }
    }
}

#[derive(Debug)]
pub struct RestoreManifest<'a> {
    pub scopes: &'a BTreeSet<&'a [u8]>,
    pub history_len: usize,
    pub logical_bytes: usize,
    pub digest: [u8; 32],
}

#[derive(Debug)]
pub struct QualifiedRestoreManifest<'a> {
    pub addresses: &'a BTreeSet<ScopeAddress>,
    pub history_len: usize,
    pub logical_bytes: usize,
    pub digest: [u8; 32],
}

#[derive(Debug)]
pub struct QualifiedScopeQueue<'a> {
    queue: QueueState<'a>,
}

#[derive(Debug)]
pub struct QualifiedQueueCheckpoint<'a> {
    sweep: &'a [u8],
    max_scopes: usize,
    max_tokens: usize,
    max_bytes: usize,
    addresses: BTreeSet<ScopeAddress>,
    history_len: usize,
    logical_bytes: usize,
    digest: [u8; 32],
    scopes: Vec<ScopeCheckpoint<'a>>,
}

impl QualifiedRestoreManifest<'_> {
    #[must_use]
    pub fn new(
        addresses: &BTreeSet<ScopeAddress>,
        history_len: usize,
        logical_bytes: usize,
        digest: [u8; 32],
    ) -> QualifiedRestoreManifest<'_> {
        QualifiedRestoreManifest {
            addresses,
            history_len,
            logical_bytes,
            digest,
        }
    }
}

impl ScopeAddress {
    #[must_use]
    pub fn legacy(scope: Vec<u8>) -> Self {
        Self {
            source: None,
            scope,
        }
    }

    #[must_use]
    pub fn qualified(source: super::s15::SourceObservationKey, scope: Vec<u8>) -> Self {
        Self {
            source: Some(source),
            scope,
        }
    }
}

impl<'a> QualifiedScopeQueue<'a> {
    pub fn new(sweep: &'a [u8], max_scopes: usize, max_tokens: usize) -> Result<Self, SweepError> {
        Ok(Self {
            queue: QueueState::new(sweep, max_scopes, max_tokens)?,
        })
    }

    pub fn publish(
        &mut self,
        publication: &super::s15::ChildPublication<'_>,
    ) -> Result<(), SweepError> {
        self.queue.seed_publication(publication)
    }

    pub fn publish_session(
        &mut self,
        session: &mut super::s15::SnapshotSession,
    ) -> Result<bool, SweepError> {
        let Some(publication) = session.take_publication()? else {
            return Ok(false);
        };
        self.publish(&publication)?;
        drop(publication);
        session.acknowledge_publication()?;
        Ok(true)
    }

    pub fn claim_child(
        &mut self,
        source: &super::s15::SourceObservationKey,
        child: &ScopeKey,
        now_ms: i64,
        lease_ms: i64,
    ) -> Result<Option<QualifiedClaim>, SweepError> {
        let scope = publication_scope_bytes(child)?;
        claim_source(&mut self.queue, source, &scope, now_ms, lease_ms)
    }

    pub fn commit(
        &mut self,
        page: QualifiedPage,
        children: Vec<Seed>,
    ) -> Result<Committed, SweepError> {
        commit_with_children_qualified(&mut self.queue, page, children)
    }

    pub fn outcome(
        &self,
        source: &super::s15::SourceObservationKey,
        child: &ScopeKey,
    ) -> Result<Option<Outcome>, SweepError> {
        let scope = publication_scope_bytes(child)?;
        Ok(self
            .queue
            .source_scope(source, &scope)
            .and_then(ScopeState::outcome))
    }

    #[must_use]
    pub fn scope_count(&self) -> usize {
        self.queue.scopes.len()
    }

    #[must_use]
    pub fn logical_bytes(&self) -> usize {
        self.queue.logical_bytes()
    }

    pub fn checkpoint(self) -> Result<QualifiedQueueCheckpoint<'a>, SweepError> {
        let queue = self.queue;
        let sweep = queue.sweep();
        let max_scopes = queue.max_scopes;
        let max_tokens = queue.max_tokens;
        let max_bytes = queue.max_bytes;
        let addresses = queue.scopes.keys().cloned().collect();
        let history_len = queue.history_len();
        let logical_bytes = queue.logical_bytes();
        let digest = queue.checkpoint_digest();
        let mut scopes = crate::try_vec_exact(queue.scopes.len(), SweepError::HistoryAllocation)?;
        scopes.extend(queue.into_scopes());
        Ok(QualifiedQueueCheckpoint {
            sweep,
            max_scopes,
            max_tokens,
            max_bytes,
            addresses,
            history_len,
            logical_bytes,
            digest,
            scopes,
        })
    }

    pub fn reopen(
        session: &mut super::s15::SnapshotSession,
        checkpoint: QualifiedQueueCheckpoint<'a>,
    ) -> Result<Self, SweepError> {
        let mut queue = Self::restore(checkpoint)?;
        queue.publish_session(session)?;
        Ok(queue)
    }

    pub fn restore(checkpoint: QualifiedQueueCheckpoint<'a>) -> Result<Self, SweepError> {
        let manifest = QualifiedRestoreManifest::new(
            &checkpoint.addresses,
            checkpoint.history_len,
            checkpoint.logical_bytes,
            checkpoint.digest,
        );
        let queue = QueueState::restore_qualified_checked(
            checkpoint.sweep,
            QueueLimits::new(
                checkpoint.max_scopes,
                checkpoint.max_tokens,
                checkpoint.max_bytes,
            ),
            manifest,
            checkpoint.scopes,
        )?;
        Ok(Self { queue })
    }
}

impl<'a> QueueState<'a> {
    pub fn new(sweep: &'a [u8], max_scopes: usize, max_tokens: usize) -> Result<Self, SweepError> {
        Self::new_with_byte_limit(
            sweep,
            QueueLimits::new(max_scopes, max_tokens, DEFAULT_QUEUE_BYTES),
        )
    }

    pub fn new_with_byte_limit(sweep: &'a [u8], limits: QueueLimits) -> Result<Self, SweepError> {
        let QueueLimits {
            max_scopes,
            max_tokens,
            max_bytes,
        } = limits;
        if sweep.is_empty() || sweep.len() > MAX_SWEEP_BYTES {
            return Err(SweepError::IdentityBytes);
        }
        Ok(Self {
            sweep,
            catalog: None,
            page_pool: None,
            max_scopes,
            max_tokens,
            max_bytes,
            tokens: 0,
            bytes: 0,
            inactive: 0,
            scopes: Scopes::new(),
        })
    }

    pub fn new_for_catalog(
        sweep: &'a [u8],
        limits: QueueLimits,
        catalog: [u8; 32],
    ) -> Result<Self, SweepError> {
        let mut queue = Self::new_with_byte_limit(sweep, limits)?;
        queue.catalog = Some(catalog);
        Ok(queue)
    }

    #[must_use]
    pub fn catalog_digest(&self) -> Option<&[u8; 32]> {
        self.catalog.as_ref()
    }

    #[cfg(kani)]
    fn restore<'b>(
        sweep: &'a [u8],
        limits: QueueLimits,
        scopes: impl IntoIterator<Item = ScopeCheckpoint<'b>>,
    ) -> Result<Self, SweepError> {
        Self::restore_with_byte_limit(sweep, limits, scopes)
    }

    pub fn restore_qualified_checked<'b>(
        sweep: &'a [u8],
        limits: QueueLimits,
        manifest: QualifiedRestoreManifest<'_>,
        scopes: impl IntoIterator<Item = ScopeCheckpoint<'b>>,
    ) -> Result<Self, SweepError> {
        let QueueLimits {
            max_scopes,
            max_tokens,
            max_bytes,
        } = limits;
        manifest::validate_qualified_restore_limits(&manifest, max_scopes, max_tokens, max_bytes)?;
        let mut queue = Self::new_with_byte_limit(
            sweep,
            QueueLimits::new(
                manifest.addresses.len(),
                manifest.history_len,
                manifest.logical_bytes,
            ),
        )?;
        for checkpoint in scopes {
            let address = ScopeAddress {
                source: checkpoint.identity.source.clone(),
                scope: checkpoint.identity.scope.clone(),
            };
            address.logical_bytes()?;
            if !manifest.addresses.contains(&address) {
                return Err(SweepError::CheckpointMismatch);
            }
            queue.restore_scope(checkpoint).map_err(restore_error)?;
        }
        if queue.tokens != manifest.history_len
            || queue.bytes != manifest.logical_bytes
            || queue.scopes.keys().ne(manifest.addresses.iter())
            || queue.checkpoint_digest() != manifest.digest
        {
            return Err(SweepError::CheckpointMismatch);
        }
        queue.max_scopes = max_scopes;
        queue.max_tokens = max_tokens;
        queue.max_bytes = max_bytes;
        Ok(queue)
    }

    pub fn restore_checked<'b>(
        sweep: &'a [u8],
        limits: QueueLimits,
        manifest: RestoreManifest<'_>,
        scopes: impl IntoIterator<Item = ScopeCheckpoint<'b>>,
    ) -> Result<Self, SweepError> {
        Self::restore_with_catalog(sweep, limits, None, manifest, scopes)
    }

    pub fn restore_with_catalog<'b>(
        sweep: &'a [u8],
        limits: QueueLimits,
        catalog: Option<[u8; 32]>,
        manifest: RestoreManifest<'_>,
        scopes: impl IntoIterator<Item = ScopeCheckpoint<'b>>,
    ) -> Result<Self, SweepError> {
        let QueueLimits {
            max_scopes,
            max_tokens,
            max_bytes,
        } = limits;
        manifest::validate_restore_limits(&manifest, max_scopes, max_tokens, max_bytes)?;
        let mut queue = Self::new_with_byte_limit(
            sweep,
            QueueLimits::new(
                manifest.scopes.len(),
                manifest.history_len,
                manifest.logical_bytes,
            ),
        )?;
        queue.catalog = catalog;
        for checkpoint in scopes {
            let scope = checkpoint.identity.scope();
            if checkpoint.identity.source.is_some() || !manifest.scopes.contains(scope) {
                return Err(SweepError::CheckpointMismatch);
            }
            queue.restore_scope(checkpoint).map_err(restore_error)?;
        }
        if queue.tokens != manifest.history_len
            || queue.bytes != manifest.logical_bytes
            || !queue
                .scopes
                .keys()
                .map(|address| address.scope_bytes())
                .eq(manifest.scopes.iter().copied())
            || queue.checkpoint_digest() != manifest.digest
        {
            return Err(SweepError::CheckpointMismatch);
        }
        queue.max_scopes = max_scopes;
        queue.max_tokens = max_tokens;
        queue.max_bytes = max_bytes;
        Ok(queue)
    }

    #[cfg(kani)]
    fn restore_with_byte_limit<'b>(
        sweep: &'a [u8],
        limits: QueueLimits,
        scopes: impl IntoIterator<Item = ScopeCheckpoint<'b>>,
    ) -> Result<Self, SweepError> {
        let max_scopes = limits.max_scopes;
        let mut queue = Self::new_with_byte_limit(sweep, limits)?;
        for checkpoint in scopes {
            if queue.scopes.len() >= max_scopes {
                return Err(SweepError::ScopeLimit);
            }
            queue.restore_scope(checkpoint)?;
        }
        Ok(queue)
    }

    fn restore_scope(&mut self, checkpoint: ScopeCheckpoint<'_>) -> Result<(), SweepError> {
        if checkpoint.sweep != self.sweep {
            return Err(SweepError::Stale);
        }
        let total = self
            .tokens
            .checked_add(checkpoint.history.len())
            .filter(|&total| total <= self.max_tokens)
            .ok_or(SweepError::HistoryLimit)?;
        checkpoint.validate()?;
        let ScopeCheckpoint {
            identity:
                ScopeIdentity {
                    scope,
                    source,
                    bindings,
                    context,
                    unavailable,
                },
            generation,
            prefix_complete,
            token,
            claimed_at_ms,
            until_ms,
            history,
            outcome,
            ..
        } = checkpoint;
        self.insert_scope(
            ScopeAddress { source, scope },
            ScopeState {
                bindings,
                context,
                generation,
                prefix_complete,
                token,
                claimed_at_ms,
                until_ms,
                history,
                outcome,
                unavailable,
            },
        )?;
        self.tokens = total;
        Ok(())
    }

    pub fn seed_scope(&mut self, identity: ScopeIdentity) -> Result<(), SweepError> {
        self.seed_with_token(identity, None)
    }

    pub fn seed_publication(
        &mut self,
        publication: &super::s15::ChildPublication<'_>,
    ) -> Result<(), SweepError> {
        let seeds = publication.qualified_seeds()?;
        let _incoming_bytes = seeds.iter().try_fold(0usize, |total, seed| {
            seed.charge_incoming_bytes(total, MAX_INCOMING_CHILD_BYTES)
        })?;
        let (mut staged, bytes) = self.prepare_children(seeds, self.bytes)?;
        if !staged.is_empty() && !self.scopes.is_empty() && self.inactive == self.scopes.len() {
            return Err(SweepError::Drained);
        }
        self.inactive = self
            .inactive
            .saturating_add(staged.values().filter(|state| state.unavailable).count());
        self.scopes.append(&mut staged);
        self.bytes = bytes;
        Ok(())
    }

    pub fn seed_with_token(
        &mut self,
        identity: ScopeIdentity,
        token: Option<Vec<u8>>,
    ) -> Result<(), SweepError> {
        self.seed(Seed { identity, token })
    }

    pub fn seed(&mut self, seed: Seed) -> Result<(), SweepError> {
        validate_token(seed.token.as_deref())?;
        if self.has_scope(seed.identity.source.as_ref(), seed.identity.scope()) {
            return Ok(());
        }
        if !self.scopes.is_empty() && self.inactive == self.scopes.len() {
            return Err(SweepError::Drained);
        }
        let (address, state) = seed.into_scope();
        self.insert_scope(address, state)
    }

    fn has_scope(&self, source: Option<&super::s15::SourceObservationKey>, scope: &[u8]) -> bool {
        self.scopes
            .keys()
            .any(|address| address.matches(source, scope))
    }

    fn insert_scope(
        &mut self,
        address: ScopeAddress,
        mut state: ScopeState,
    ) -> Result<(), SweepError> {
        if self.has_scope(address.source.as_ref(), &address.scope) {
            return Err(SweepError::DuplicateScope);
        }
        if self.scopes.len() >= self.max_scopes {
            return Err(SweepError::ScopeLimit);
        }
        address.source_bytes()?;
        validate_identity_parts(&address.scope, &state.bindings, &state.context)?;
        let address_bytes = address.logical_bytes()?;
        let bytes = state.charge_bytes(address_bytes, self.bytes, self.max_bytes)?;
        if !state
            .history
            .windows(2)
            .all(|pair| matches!(pair, [first, second] if first < second))
        {
            return Err(SweepError::InvalidCheckpoint);
        }
        let inner_address = ScopeAddress {
            source: address.source,
            scope: try_compact_capacity(address.scope)?,
        };
        state.compact_on_admission()?;
        self.inactive = self
            .inactive
            .saturating_add(usize::from(state.unavailable || state.outcome.is_some()));
        self.scopes.insert(inner_address, state);
        self.bytes = bytes;
        Ok(())
    }

    fn prepare_children(
        &self,
        children: Vec<Seed>,
        mut retained_bytes: usize,
    ) -> Result<(Scopes, usize), SweepError> {
        let mut staged = Scopes::new();
        let remaining = self.max_scopes.saturating_sub(self.scopes.len());
        for child in children {
            validate_token(child.token.as_deref())?;
            let scope = child.identity.scope();
            let address = ScopeAddress {
                source: child.identity.source.clone(),
                scope: scope.to_vec(),
            };
            if self.scopes.contains_key(&address) || staged.contains_key(&address) {
                continue;
            }
            if staged.len() >= remaining {
                return Err(SweepError::ScopeLimit);
            }
            let (next_address, mut state) = child.into_scope();
            next_address.source_bytes()?;
            validate_identity_parts(&next_address.scope, &state.bindings, &state.context)?;
            let address_bytes = next_address.logical_bytes()?;
            retained_bytes = state.charge_bytes(address_bytes, retained_bytes, self.max_bytes)?;
            let inner_address = ScopeAddress {
                source: next_address.source,
                scope: try_compact_capacity(next_address.scope)?,
            };
            state.compact_on_admission()?;
            staged.insert(inner_address, state);
        }
        Ok((staged, retained_bytes))
    }

    fn page_bytes(
        &self,
        previous: Option<&[u8]>,
        next: Option<&[u8]>,
        digest_bytes: usize,
    ) -> Result<usize, SweepError> {
        let bytes = self
            .bytes
            .checked_sub(slice_bytes(previous))
            .ok_or(SweepError::ByteLimit)?;
        let resolved_bytes = add_bytes(bytes, slice_bytes(next), self.max_bytes)?;
        add_bytes(resolved_bytes, digest_bytes, self.max_bytes)
    }

    #[must_use]
    pub fn logical_bytes(&self) -> usize {
        self.bytes
    }

    #[must_use]
    pub fn checkpoint_digest(&self) -> [u8; 32] {
        manifest::checkpoint_digest(self.sweep, self.catalog_digest(), &self.scopes)
    }

    #[must_use]
    pub fn sweep(&self) -> &'a [u8] {
        self.sweep
    }

    #[must_use]
    pub fn scope(&self, scope: &[u8]) -> Option<&ScopeState> {
        self.scope_state(None, scope)
    }

    #[must_use]
    pub fn source_scope(
        &self,
        source: &super::s15::SourceObservationKey,
        scope: &[u8],
    ) -> Option<&ScopeState> {
        self.scope_state(Some(source), scope)
    }

    pub fn source_lease_identity(
        &self,
        source: &super::s15::SourceObservationKey,
        scope: &[u8],
    ) -> Result<Option<QualifiedLeaseIdentity>, SweepError> {
        let Some(state) = self.source_scope(source, scope) else {
            return Ok(None);
        };
        Ok(Some(QualifiedLeaseIdentity {
            source: source.clone(),
            sweep: copy_bytes(self.sweep)?,
            scope: copy_bytes(scope)?,
            bindings: copy_bytes(state.bindings())?,
            context: copy_bytes(state.context())?,
            generation: state.generation,
            token: state.token().map(copy_bytes).transpose()?,
        }))
    }

    pub(super) fn scope_state(
        &self,
        source: Option<&super::s15::SourceObservationKey>,
        scope: &[u8],
    ) -> Option<&ScopeState> {
        self.scopes
            .iter()
            .find(|(address, _)| address.matches(source, scope))
            .map(|(_, state)| state)
    }

    pub(super) fn scope_state_mut(
        &mut self,
        source: Option<&super::s15::SourceObservationKey>,
        scope: &[u8],
    ) -> Option<&mut ScopeState> {
        self.scopes
            .iter_mut()
            .find(|(address, _)| address.matches(source, scope))
            .map(|(_, state)| state)
    }

    #[must_use]
    pub fn history_len(&self) -> usize {
        self.tokens
    }

    #[must_use]
    pub fn lease_identity<'b>(&'b self, scope: &'b [u8]) -> Option<LeaseIdentity<'b>> {
        let state = self.scope_state(None, scope)?;
        Some(LeaseIdentity {
            sweep: self.sweep,
            scope,
            bindings: state.bindings(),
            context: state.context(),
            generation: state.generation,
            token: state.token(),
        })
    }

    pub fn into_scopes(self) -> impl Iterator<Item = ScopeCheckpoint<'a>> + 'a {
        let sweep = self.sweep;
        self.scopes
            .into_iter()
            .map(move |(address, state)| ScopeCheckpoint {
                sweep,
                identity: ScopeIdentity {
                    scope: address.scope,
                    source: address.source,
                    bindings: state.bindings,
                    context: state.context,
                    unavailable: state.unavailable,
                },
                generation: state.generation,
                prefix_complete: state.prefix_complete,
                token: state.token,
                claimed_at_ms: state.claimed_at_ms,
                until_ms: state.until_ms,
                history: state.history,
                outcome: state.outcome,
            })
    }
}

#[derive(Debug)]
pub struct Seed {
    pub identity: ScopeIdentity,
    pub token: Option<Vec<u8>>,
}

pub(super) fn publication_scope_bytes(scope: &ScopeKey) -> Result<Vec<u8>, SweepError> {
    let native = inventory_engine::inventory::ownership_scope_bytes(scope, &[])
        .map_err(|_| SweepError::IdentityBytes)?;
    let context = scope.context();
    let native_len = u32::try_from(native.len()).map_err(|_| SweepError::IdentityBytes)?;
    let context_len = context.map_or(0, |_| std::mem::size_of::<[u8; 32]>());
    let prefix = b"aws-inventory/assessment/local-scope/v1\0";
    let capacity = prefix
        .len()
        .checked_add(std::mem::size_of::<u32>())
        .and_then(|length| length.checked_add(native.len()))
        .and_then(|length| length.checked_add(1))
        .and_then(|length| length.checked_add(context_len))
        .filter(|&length| length <= MAX_SCOPE_BYTES)
        .ok_or(SweepError::IdentityBytes)?;
    let mut identity = crate::try_vec_exact(capacity, SweepError::HistoryAllocation)?;
    identity.extend_from_slice(prefix);
    identity.extend_from_slice(&native_len.to_be_bytes());
    identity.extend_from_slice(&native);
    match context {
        Some(present_context) => {
            identity.push(1);
            identity.extend_from_slice(present_context.as_bytes());
        }
        None => identity.push(0),
    }
    Ok(identity)
}

impl Seed {
    pub fn for_publication(
        source: &super::s15::ChildPublication<'_>,
        child: &ScopeKey,
    ) -> Result<Self, SweepError> {
        if !source.children().contains(&child) {
            return Err(SweepError::InvalidCheckpoint);
        }
        let context = child
            .context()
            .map_or_else(Vec::new, |hash| hash.as_bytes().to_vec());
        let scope = publication_scope_bytes(child)?;
        let identity = ScopeIdentity::new(scope, Vec::new(), context)?
            .for_source(source.source().to_owned())?;
        Ok(Self {
            identity,
            token: None,
        })
    }
}

impl Seed {
    #[must_use]
    pub fn unavailable(mut self) -> Self {
        self.identity.unavailable = true;
        self
    }

    fn charge_incoming_bytes(&self, total: usize, limit: usize) -> Result<usize, SweepError> {
        [
            self.identity.scope.len(),
            self.identity.bindings.len(),
            self.identity.context.len(),
            slice_bytes(self.token.as_deref()),
        ]
        .into_iter()
        .try_fold(total, |bytes, len| add_bytes(bytes, len, limit))
    }

    fn into_scope(self) -> (ScopeAddress, ScopeState) {
        let ScopeIdentity {
            scope,
            source,
            bindings,
            context,
            unavailable,
        } = self.identity;
        (
            ScopeAddress { source, scope },
            ScopeState {
                bindings,
                context,
                generation: 0,
                prefix_complete: !unavailable && self.token.is_none(),
                token: self.token,
                claimed_at_ms: None,
                until_ms: None,
                history: Vec::new(),
                outcome: None,
                unavailable,
            },
        )
    }
}

fn validate_token(cursor: Option<&[u8]>) -> Result<(), SweepError> {
    if cursor.is_some_and(|bytes| !decision::token_within_bound(bytes.len(), MAX_TOKEN_BYTES)) {
        return Err(SweepError::TokenBytes);
    }
    Ok(())
}

record! {
    #[derive(Debug)]
    pub struct ScopeIdentity {
        scope: Vec<u8>,
        source: Option<super::s15::SourceObservationKey>,
        bindings: Vec<u8> => borrow &[u8],
        context: Vec<u8> => borrow &[u8],
        unavailable: bool,
    }
}

impl PartialEq for ScopeIdentity {
    fn eq(&self, other: &Self) -> bool {
        self.scope == other.scope
            && self.source == other.source
            && self.bindings == other.bindings
            && self.context == other.context
            && self.unavailable == other.unavailable
    }
}

impl Eq for ScopeIdentity {}

impl ScopeIdentity {
    pub fn new(scope: Vec<u8>, bindings: Vec<u8>, context: Vec<u8>) -> Result<Self, SweepError> {
        validate_identity_parts(&scope, &bindings, &context)?;
        Ok(Self {
            scope: try_compact_capacity(scope)?,
            source: None,
            bindings: try_compact_capacity(bindings)?,
            context: try_compact_capacity(context)?,
            unavailable: false,
        })
    }

    #[must_use]
    pub fn scope(&self) -> &[u8] {
        &self.scope
    }

    #[must_use]
    pub fn source(&self) -> Option<&super::s15::SourceObservationKey> {
        self.source.as_ref()
    }

    pub fn for_source(
        mut self,
        source: super::s15::SourceObservationKey,
    ) -> Result<Self, SweepError> {
        let address = ScopeAddress::qualified(source.clone(), self.scope.clone());
        address.logical_bytes()?;
        self.source = Some(source);
        Ok(self)
    }

    #[must_use]
    pub fn is_unavailable(&self) -> bool {
        self.unavailable
    }
}

#[derive(Debug)]
pub struct ScopeCheckpoint<'a> {
    pub sweep: &'a [u8],
    pub identity: ScopeIdentity,
    pub generation: i64,
    pub prefix_complete: bool,
    pub token: Option<Vec<u8>>,
    pub claimed_at_ms: Option<i64>,
    pub until_ms: Option<i64>,
    pub history: Vec<[u8; 32]>,
    pub outcome: Option<Outcome>,
}

impl ScopeCheckpoint<'_> {
    fn validate(&self) -> Result<(), SweepError> {
        validate_identity_parts(
            &self.identity.scope,
            &self.identity.bindings,
            &self.identity.context,
        )?;
        validate_token(self.token.as_deref())?;
        if self.outcome == Some(Outcome::Complete) {
            use inventory_core::inventory::sweep_cursor::SweepCursorMarker;
            if matches!(
                SweepCursorMarker::read(self.token.as_deref()),
                SweepCursorMarker::Partial | SweepCursorMarker::Malformed
            ) {
                return Err(SweepError::InvalidCheckpoint);
            }
        }
        let settled = self.outcome.is_some();
        let has_history = !self.history.is_empty();
        let valid_lease = match (self.claimed_at_ms, self.until_ms) {
            (None, None) => true,
            (Some(start), Some(until)) => 0 <= start && start < until,
            _ => false,
        };
        if self.generation < 0
            || !valid_lease
            || (self.generation == 0 && (has_history || self.until_ms.is_some() || settled))
            || (self.identity.unavailable && self.prefix_complete)
            || (!settled
                && !has_history
                && !self.identity.unavailable
                && self.prefix_complete != self.token.is_none())
            || (settled && self.until_ms.is_some())
            || (!has_history && self.token.is_some() && self.prefix_complete)
            || (!settled && has_history && self.token.is_none())
            || (self.identity.unavailable
                && (self.generation != 0
                    || has_history
                    || self.claimed_at_ms.is_some()
                    || self.until_ms.is_some()
                    || settled))
        {
            return Err(SweepError::InvalidCheckpoint);
        }
        Ok(())
    }
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct QualifiedLeaseIdentity {
        source: super::s15::SourceObservationKey => borrow &super::s15::SourceObservationKey,
        sweep: Vec<u8> => borrow &[u8],
        scope: Vec<u8> => borrow &[u8],
        bindings: Vec<u8>,
        context: Vec<u8>,
        generation: i64 => value,
        token: Option<Vec<u8>>,
    }
}

impl QualifiedLeaseIdentity {
    #[must_use]
    pub fn lease(&self) -> LeaseIdentity<'_> {
        LeaseIdentity {
            sweep: &self.sweep,
            scope: &self.scope,
            bindings: &self.bindings,
            context: &self.context,
            generation: self.generation,
            token: self.token.as_deref(),
        }
    }
}

#[derive(Debug)]
pub struct QualifiedClaim {
    pub claim: Claim,
    pub lease: QualifiedLeaseIdentity,
}

#[derive(Debug)]
pub struct QualifiedPageProgress {
    pub observed_at_ms: i64,
    pub next_token: Option<Vec<u8>>,
    pub continuation_digest: Option<[u8; 32]>,
    pub done: bool,
    pub keep_ms: Option<i64>,
}

#[derive(Debug)]
pub struct QualifiedPage {
    lease: QualifiedLeaseIdentity,
    progress: QualifiedPageProgress,
}

pub(super) struct QualifiedPageParts {
    lease: QualifiedLeaseIdentity,
    observed_at_ms: i64,
    next_token: Option<Vec<u8>>,
    continuation_digest: Option<[u8; 32]>,
    done: bool,
    keep_ms: Option<i64>,
}

impl QualifiedPage {
    pub fn new(
        lease: QualifiedLeaseIdentity,
        source: &super::s15::SourceObservationKey,
        progress: QualifiedPageProgress,
    ) -> Result<Self, SweepError> {
        if lease.source() != source {
            return Err(SweepError::Stale);
        }
        Ok(Self { lease, progress })
    }

    pub(super) fn into_parts(self) -> QualifiedPageParts {
        let QualifiedPageProgress {
            observed_at_ms,
            next_token,
            continuation_digest,
            done,
            keep_ms,
        } = self.progress;
        QualifiedPageParts {
            lease: self.lease,
            observed_at_ms,
            next_token,
            continuation_digest,
            done,
            keep_ms,
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct LeaseIdentity<'a> {
    pub sweep: &'a [u8],
    pub scope: &'a [u8],
    pub bindings: &'a [u8],
    pub context: &'a [u8],
    pub generation: i64,
    pub token: Option<&'a [u8]>,
}

fn restore_error(error: SweepError) -> SweepError {
    match error {
        SweepError::HistoryLimit | SweepError::ByteLimit => SweepError::CheckpointMismatch,
        SweepError::Shape
        | SweepError::TokenBytes
        | SweepError::Clock
        | SweepError::Stale
        | SweepError::Interval
        | SweepError::Deadline
        | SweepError::Generation
        | SweepError::IdentityBytes
        | SweepError::DuplicateScope
        | SweepError::Snapshot(_)
        | SweepError::ScopeLimit
        | SweepError::Drained
        | SweepError::HistoryAllocation
        | SweepError::InvalidCheckpoint
        | SweepError::CheckpointMismatch
        | SweepError::ChildLimit => error,
    }
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum SweepError {
    #[error("continuation token and digest are inconsistent")]
    Shape,
    #[error("continuation token exceeds the byte bound")]
    TokenBytes,
    #[error("observation time is negative")]
    Clock,
    #[error("lease is stale")]
    Stale,
    #[error("lease interval must be at least one millisecond")]
    Interval,
    #[error("continuation deadline overflows")]
    Deadline,
    #[error("continuation token history limit exceeded")]
    HistoryLimit,
    #[error("lease generation overflows")]
    Generation,
    #[error("sweep or scope identity is empty or exceeds its byte bound")]
    IdentityBytes,
    #[error("scope already belongs to the sweep")]
    DuplicateScope,
    #[error(transparent)]
    Snapshot(#[from] super::s15::SnapshotError),
    #[error("queue scope limit exceeded")]
    ScopeLimit,
    #[error("completed sweep cannot admit new work")]
    Drained,
    #[error("could not reserve bounded snapshot storage")]
    HistoryAllocation,
    #[error("scope checkpoint has invalid lease, settlement, or digest history")]
    InvalidCheckpoint,
    #[error("scope checkpoints do not match the authoritative manifest")]
    CheckpointMismatch,
    #[error("queue logical byte limit exceeded")]
    ByteLimit,
    #[error("page child count limit exceeded")]
    ChildLimit,
}

record! {
    #[derive(Debug, PartialEq, Eq)]
    pub struct ScopeState {
        bindings: Vec<u8> => borrow &[u8],
        context: Vec<u8> => borrow &[u8],
        generation: i64 => value,
        token: Option<Vec<u8>>,
        claimed_at_ms: Option<i64> => value,
        until_ms: Option<i64> => value,
        history: Vec<[u8; 32]> => borrow &[[u8; 32]],
        outcome: Option<Outcome> => value,
        unavailable: bool,
        prefix_complete: bool => value,
    }
}

#[derive(Debug)]
pub struct Page<'a> {
    pub lease: LeaseIdentity<'a>,
    pub observed_at_ms: i64,
    pub next_token: Option<Vec<u8>>,
    pub continuation_digest: Option<[u8; 32]>,
    pub done: bool,
    pub keep_ms: Option<i64>,
}

impl ScopeState {
    fn compact_on_admission(&mut self) -> Result<(), SweepError> {
        self.bindings = try_compact_capacity(std::mem::take(&mut self.bindings))?;
        self.context = try_compact_capacity(std::mem::take(&mut self.context))?;
        self.token = self.token.take().map(try_compact_capacity).transpose()?;
        self.history = try_compact_capacity(std::mem::take(&mut self.history))?;
        Ok(())
    }

    fn record_digest(&mut self, index: usize, digest: &[u8; 32]) -> Result<(), SweepError> {
        let len = self.history.len();
        let needs_growth = len == self.history.capacity();
        if needs_growth {
            self.history
                .try_reserve_exact(len.max(1))
                .map_err(|_| SweepError::HistoryAllocation)?;
        }
        self.history.insert(index, *digest);
        Ok(())
    }

    fn charge_bytes(
        &self,
        address_bytes: usize,
        total: usize,
        limit: usize,
    ) -> Result<usize, SweepError> {
        let history_bytes = self
            .history
            .len()
            .checked_mul(DIGEST_BYTES)
            .ok_or(SweepError::ByteLimit)?;
        [
            address_bytes,
            self.bindings.len(),
            self.context.len(),
            slice_bytes(self.token()),
            history_bytes,
        ]
        .into_iter()
        .try_fold(total, |bytes, len| add_bytes(bytes, len, limit))
    }

    #[must_use]
    pub fn token(&self) -> Option<&[u8]> {
        self.token.as_deref()
    }

    #[must_use]
    pub fn is_unavailable(&self) -> bool {
        self.unavailable
    }

    #[must_use]
    pub fn history_len(&self) -> usize {
        self.history.len()
    }
}

fn copy_bytes(bytes: &[u8]) -> Result<Vec<u8>, SweepError> {
    let mut copy = crate::try_vec_exact(bytes.len(), SweepError::HistoryAllocation)?;
    copy.extend_from_slice(bytes);
    Ok(copy)
}

pub(super) fn try_compact_capacity<T>(values: Vec<T>) -> Result<Vec<T>, SweepError> {
    if values
        .len()
        .checked_mul(RETAINED_CAPACITY_FACTOR)
        .is_some_and(|limit| values.capacity() <= limit)
    {
        return Ok(values);
    }
    let mut compacted = crate::try_vec_exact(values.len(), SweepError::HistoryAllocation)?;
    compacted.extend(values);
    Ok(compacted)
}

fn validate_identity_parts(
    scope: &[u8],
    bindings: &[u8],
    context: &[u8],
) -> Result<(), SweepError> {
    if scope.is_empty()
        || scope.len() > MAX_SCOPE_BYTES
        || bindings.len() > MAX_BINDINGS_BYTES
        || context.len() > MAX_CONTEXT_BYTES
    {
        return Err(SweepError::IdentityBytes);
    }
    Ok(())
}

fn slice_bytes(bytes: Option<&[u8]>) -> usize {
    bytes.map_or(0, <[u8]>::len)
}

fn add_bytes(total: usize, len: usize, limit: usize) -> Result<usize, SweepError> {
    total
        .checked_add(len)
        .filter(|&bytes| bytes <= limit)
        .ok_or(SweepError::ByteLimit)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{
        LeaseIdentity, Page, QueueLimits, QueueState, RestoreManifest, ScopeCheckpoint,
        ScopeIdentity, Seed, SweepError, claim, commit,
    };

    fn oversized_bytes() -> Vec<u8> {
        let mut bytes = Vec::with_capacity(256);
        bytes.push(7);
        bytes
    }
    #[test]
    fn duplicate_seed_preserves_first_metadata_and_token_through_restore() -> Result<(), SweepError>
    {
        let mut queue = QueueState::new_with_byte_limit(b"sweep", QueueLimits::new(1, 0, 32))?;
        let identity = |bindings: Vec<u8>, context: Vec<u8>| {
            ScopeIdentity::new(b"scope".to_vec(), bindings, context)
        };
        queue.seed_with_token(identity(vec![1], vec![2])?, Some(b"first".to_vec()))?;
        let before = queue.checkpoint_digest();

        for (bindings, context, token) in [
            (vec![1], vec![2], b"second".as_slice()),
            (vec![3], vec![2], b"third".as_slice()),
            (vec![1], vec![3], b"fourth".as_slice()),
        ] {
            queue.seed_with_token(identity(bindings, context)?, Some(token.to_vec()))?;
            assert_eq!(queue.checkpoint_digest(), before);
            assert_eq!(queue.logical_bytes(), 12);
            let retained = queue.scope(b"scope").ok_or(SweepError::Stale)?;
            assert_eq!(retained.bindings(), &[1]);
            assert_eq!(retained.context(), &[2]);
            assert_eq!(retained.token(), Some(b"first".as_slice()));
        }

        let scopes = BTreeSet::from([&b"scope"[..]]);
        let manifest = RestoreManifest {
            scopes: &scopes,
            history_len: queue.history_len(),
            logical_bytes: queue.logical_bytes(),
            digest: queue.checkpoint_digest(),
        };
        let restored = QueueState::restore_checked(
            b"sweep",
            QueueLimits::new(1, 0, 32),
            manifest,
            queue.into_scopes(),
        )?;
        let retained = restored.scope(b"scope").ok_or(SweepError::Stale)?;
        assert_eq!(retained.bindings(), &[1]);
        assert_eq!(retained.context(), &[2]);
        assert_eq!(retained.token(), Some(b"first".as_slice()));
        Ok(())
    }

    fn unavailable_seed(scope: &[u8], bindings: &[u8], token: &[u8]) -> Result<Seed, SweepError> {
        Ok(Seed {
            identity: ScopeIdentity::new(scope.to_vec(), bindings.to_vec(), Vec::new())?,
            token: Some(token.to_vec()),
        }
        .unavailable())
    }

    #[test]
    fn duplicate_seed_preserves_first_availability_in_both_orders() -> Result<(), SweepError> {
        assert_available_first()?;
        assert_unavailable_first()?;
        Ok(())
    }

    fn assert_available_first() -> Result<(), SweepError> {
        let available = ScopeIdentity::new(b"scope".to_vec(), b"first".to_vec(), Vec::new())?;
        let unavailable = unavailable_seed(b"scope", b"first", b"first-token")?;
        assert_ne!(&available, &unavailable.identity);
        let mut queue = QueueState::new_with_byte_limit(b"sweep", QueueLimits::new(2, 0, 64))?;
        queue.seed_with_token(available, Some(b"first-token".to_vec()))?;
        let before = queue.checkpoint_digest();
        let bytes = queue.logical_bytes();
        queue.seed_with_token(unavailable.identity, Some(b"retry-token".to_vec()))?;
        assert_eq!(queue.checkpoint_digest(), before);
        assert_eq!(queue.logical_bytes(), bytes);
        let retained = queue.scope(b"scope").ok_or(SweepError::Stale)?;
        assert!(!retained.is_unavailable());
        assert_eq!(retained.bindings(), b"first");
        assert_eq!(retained.token(), Some(b"first-token".as_slice()));
        queue.seed_scope(ScopeIdentity::new(
            b"next".to_vec(),
            b"valid".to_vec(),
            Vec::new(),
        )?)?;
        assert!(claim(&mut queue, b"scope", 0, 10)?.is_some());
        Ok(())
    }

    fn assert_unavailable_first() -> Result<(), SweepError> {
        let mut queue = QueueState::new_with_byte_limit(b"sweep", QueueLimits::new(1, 0, 64))?;
        let unavailable = unavailable_seed(b"scope", b"first", b"first-token")?;
        queue.seed_with_token(unavailable.identity, Some(b"first-token".to_vec()))?;
        let before = queue.checkpoint_digest();
        let bytes = queue.logical_bytes();
        queue.seed_with_token(
            ScopeIdentity::new(b"scope".to_vec(), b"retry".to_vec(), Vec::new())?,
            Some(b"retry-token".to_vec()),
        )?;
        assert_eq!(queue.checkpoint_digest(), before);
        assert_eq!(queue.logical_bytes(), bytes);
        let retained = queue.scope(b"scope").ok_or(SweepError::Stale)?;
        assert!(retained.is_unavailable());
        assert_eq!(retained.bindings(), b"first");
        assert_eq!(retained.token(), Some(b"first-token".as_slice()));
        assert!(claim(&mut queue, b"scope", 0, 10)?.is_none());
        assert_eq!(
            queue.seed_scope(ScopeIdentity::new(
                b"next".to_vec(),
                b"valid".to_vec(),
                Vec::new()
            )?),
            Err(SweepError::Drained)
        );
        let manifest = RestoreManifest {
            scopes: &BTreeSet::from([&b"scope"[..]]),
            history_len: queue.history_len(),
            logical_bytes: queue.logical_bytes(),
            digest: queue.checkpoint_digest(),
        };
        let restored = QueueState::restore_checked(
            b"sweep",
            QueueLimits::new(1, 0, 64),
            manifest,
            queue.into_scopes(),
        )?;
        assert!(
            restored
                .scope(b"scope")
                .ok_or(SweepError::Stale)?
                .is_unavailable()
        );
        Ok(())
    }

    #[test]
    fn restore_rejects_opposite_availability_for_duplicate_scope() -> Result<(), SweepError> {
        let checkpoints = [
            [
                availability_checkpoint(false)?,
                availability_checkpoint(true)?,
            ],
            [
                availability_checkpoint(true)?,
                availability_checkpoint(false)?,
            ],
        ];
        let scopes = BTreeSet::from([&b"scope"[..]]);
        for current_checkpoints in checkpoints {
            assert!(matches!(
                QueueState::restore_checked(
                    b"sweep",
                    QueueLimits::new(1, 0, 32),
                    RestoreManifest {
                        scopes: &scopes,
                        history_len: 0,
                        logical_bytes: 21,
                        digest: [0; 32],
                    },
                    current_checkpoints,
                ),
                Err(SweepError::DuplicateScope)
            ));
        }
        Ok(())
    }

    fn availability_checkpoint(unavailable: bool) -> Result<ScopeCheckpoint<'static>, SweepError> {
        let identity = ScopeIdentity::new(b"scope".to_vec(), b"first".to_vec(), Vec::new())?;
        let inner_identity = if unavailable {
            Seed {
                identity,
                token: Some(b"first-token".to_vec()),
            }
            .unavailable()
            .identity
        } else {
            identity
        };
        Ok(ScopeCheckpoint {
            sweep: b"sweep",
            identity: inner_identity,
            generation: 0,
            prefix_complete: false,
            token: Some(b"first-token".to_vec()),
            claimed_at_ms: None,
            until_ms: None,
            history: Vec::new(),
            outcome: None,
        })
    }

    #[test]
    fn restore_validates_both_ends_of_the_lease() -> Result<(), SweepError> {
        let sweep = b"sweep";
        for (start, end, valid) in [
            (None, None, true),
            (Some(0), Some(1), true),
            (Some(100), Some(101), true),
            (None, Some(101), false),
            (Some(100), None, false),
            (Some(-1), Some(101), false),
            (Some(100), Some(100), false),
            (Some(101), Some(100), false),
        ] {
            let mut source = QueueState::new(sweep, 1, 0)?;
            source.seed_scope(ScopeIdentity::new(vec![7], Vec::new(), Vec::new())?)?;
            if valid {
                if let (Some(present_start), Some(present_end)) = (start, end) {
                    claim(
                        &mut source,
                        &[7],
                        present_start,
                        present_end - present_start,
                    )?;
                }
            }
            let scopes = BTreeSet::from([&b"\x07"[..]]);
            let manifest = RestoreManifest {
                scopes: &scopes,
                history_len: source.history_len(),
                logical_bytes: source.logical_bytes(),
                digest: source.checkpoint_digest(),
            };
            let restored = if valid {
                QueueState::restore_checked(
                    sweep,
                    QueueLimits::new(1, 0, usize::MAX),
                    manifest,
                    source.into_scopes(),
                )
            } else {
                QueueState::restore_checked(
                    sweep,
                    QueueLimits::new(1, 0, usize::MAX),
                    manifest,
                    [ScopeCheckpoint {
                        sweep,
                        identity: ScopeIdentity::new(vec![7], Vec::new(), Vec::new())?,
                        generation: 1,
                        prefix_complete: true,
                        token: None,
                        claimed_at_ms: start,
                        until_ms: end,
                        history: Vec::new(),
                        outcome: None,
                    }],
                )
            };
            if valid {
                let resolved_restored = restored?;
                let state = resolved_restored
                    .scope(&[7])
                    .ok_or(SweepError::InvalidCheckpoint)?;
                assert_eq!(state.claimed_at_ms(), start);
                assert_eq!(state.until_ms(), end);
            } else {
                assert!(matches!(restored, Err(SweepError::InvalidCheckpoint)));
            }
        }
        Ok(())
    }

    #[test]
    fn restore_rejects_manifest_limits_before_reading_checkpoints() {
        use std::cell::Cell;

        let scopes = BTreeSet::from([&b"allowed"[..]]);
        for (max_scopes, max_tokens, max_bytes, history_len, logical_bytes, expected) in [
            (0, 0, 7, 0, 7, SweepError::ScopeLimit),
            (1, 0, 39, 1, 39, SweepError::HistoryLimit),
            (1, 0, 6, 0, 7, SweepError::ByteLimit),
            (1, 1, 7, 0, 6, SweepError::CheckpointMismatch),
        ] {
            let read = Cell::new(false);
            let checkpoints = std::iter::from_fn(|| {
                read.set(true);
                None::<ScopeCheckpoint<'_>>
            });
            let result = QueueState::restore_checked(
                b"sweep",
                QueueLimits::new(max_scopes, max_tokens, max_bytes),
                RestoreManifest {
                    scopes: &scopes,
                    history_len,
                    logical_bytes,
                    digest: [0; 32],
                },
                checkpoints,
            );
            assert!(matches!(result, Err(error) if error == expected));
            assert!(!read.get());
        }
    }

    #[test]
    fn restore_rejects_invalid_manifest_scope_totals_before_reading_checkpoints() {
        use std::cell::Cell;

        let scopes = BTreeSet::from([&b"a"[..], &b"b"[..]]);
        for (max_scopes, max_bytes, logical_bytes, expected) in [
            (1, 3, 3, SweepError::ScopeLimit),
            (2, 1, 1, SweepError::CheckpointMismatch),
        ] {
            let read = Cell::new(false);
            let checkpoints = std::iter::from_fn(|| {
                read.set(true);
                None::<ScopeCheckpoint<'_>>
            });
            let result = QueueState::restore_checked(
                b"sweep",
                QueueLimits::new(max_scopes, 0, max_bytes),
                RestoreManifest {
                    scopes: &scopes,
                    history_len: 0,
                    logical_bytes,
                    digest: [0; 32],
                },
                checkpoints,
            );
            assert!(matches!(result, Err(error) if error == expected));
            assert!(!read.get());
        }
    }

    #[test]
    fn restore_rejects_membership_and_size_limits_before_checkpoint_validation()
    -> Result<(), SweepError> {
        let scopes = BTreeSet::from([&b"allowed"[..]]);
        let oversized = ScopeCheckpoint {
            sweep: b"sweep",
            identity: ScopeIdentity::new(b"extra".to_vec(), Vec::new(), Vec::new())?,
            generation: 0,
            prefix_complete: true,
            token: None,
            claimed_at_ms: None,
            until_ms: None,
            history: Vec::new(),
            outcome: None,
        };
        let result = QueueState::restore_checked(
            b"sweep",
            QueueLimits::new(1, 0, 7),
            RestoreManifest {
                scopes: &scopes,
                history_len: 0,
                logical_bytes: 7,
                digest: [0; 32],
            },
            [oversized],
        );
        assert!(matches!(result, Err(SweepError::CheckpointMismatch)));

        let mut original = QueueState::new(b"sweep", 1, 0)?;
        original.seed_scope(ScopeIdentity::new(
            b"allowed".to_vec(),
            Vec::new(),
            Vec::new(),
        )?)?;
        let manifest = RestoreManifest {
            scopes: &scopes,
            history_len: original.history_len(),
            logical_bytes: original.logical_bytes(),
            digest: original.checkpoint_digest(),
        };
        let next_oversized = original.into_scopes().map(|mut checkpoint| {
            checkpoint.identity.bindings.push(1);
            checkpoint
        });
        let next_result = QueueState::restore_checked(
            b"sweep",
            QueueLimits::new(1, 0, 8),
            manifest,
            next_oversized,
        );
        assert!(matches!(next_result, Err(SweepError::CheckpointMismatch)));
        Ok(())
    }

    #[test]
    fn restore_rejects_nonmember_before_checkpoint_validation() -> Result<(), SweepError> {
        let scopes = BTreeSet::from([&b"allowed"[..]]);
        let mut checkpoint = ScopeCheckpoint {
            sweep: b"sweep",
            identity: ScopeIdentity::new(b"extra".to_vec(), Vec::new(), Vec::new())?,
            generation: 0,
            prefix_complete: true,
            token: None,
            claimed_at_ms: None,
            until_ms: None,
            history: Vec::new(),
            outcome: None,
        };
        checkpoint.token = Some(oversized_bytes());
        let result = QueueState::restore_checked(
            b"sweep",
            QueueLimits::new(1, 0, 7),
            RestoreManifest {
                scopes: &scopes,
                history_len: 0,
                logical_bytes: 7,
                digest: [0; 32],
            },
            [checkpoint],
        );
        assert!(matches!(result, Err(SweepError::CheckpointMismatch)));
        Ok(())
    }

    #[test]
    fn restore_compacts_oversized_capacity_in_each_component() -> Result<(), SweepError> {
        let sweep = b"sweep";
        let mut source = QueueState::new(sweep, 1, 1)?;
        source.seed_scope(ScopeIdentity::new(vec![7], vec![7], vec![7])?)?;
        claim(&mut source, &[7], 100, 20)?;
        commit(
            &mut source,
            &[7],
            Page {
                lease: LeaseIdentity {
                    sweep,
                    scope: &[7],
                    bindings: &[7],
                    context: &[7],
                    generation: 1,
                    token: None,
                },
                observed_at_ms: 100,
                next_token: Some(vec![7]),
                continuation_digest: Some([1; 32]),
                done: false,
                keep_ms: Some(1),
            },
        )?;
        let scopes = BTreeSet::from([&b"\x07"[..]]);
        let history_len = source.history_len();
        let logical_bytes = source.logical_bytes();
        let digest = source.checkpoint_digest();
        let manifest = RestoreManifest {
            scopes: &scopes,
            history_len,
            logical_bytes,
            digest,
        };
        let checkpoints = source.into_scopes().map(|mut checkpoint| {
            checkpoint.identity.scope = oversized_bytes();
            checkpoint.identity.bindings = oversized_bytes();
            checkpoint.identity.context = oversized_bytes();
            checkpoint.token = Some(oversized_bytes());
            let mut history = Vec::with_capacity(256);
            history.extend_from_slice(&checkpoint.history);
            checkpoint.history = history;
            checkpoint
        });
        let restored = QueueState::restore_checked(
            sweep,
            QueueLimits::new(1, 1, manifest.logical_bytes),
            manifest,
            checkpoints,
        )?;
        let mut next_checkpoints = restored.into_scopes();
        let checkpoint = next_checkpoints
            .next()
            .ok_or(SweepError::InvalidCheckpoint)?;
        let identity = checkpoint.identity;
        for bytes in [identity.scope, identity.bindings, identity.context] {
            assert_eq!(bytes.as_slice(), &[7]);
            assert!(bytes.capacity() <= 2);
        }
        let token = checkpoint.token.ok_or(SweepError::InvalidCheckpoint)?;
        assert_eq!(token.as_slice(), &[7]);
        assert!(token.capacity() <= 2);
        assert_eq!(checkpoint.history.as_slice(), &[[1; 32]]);
        assert!(checkpoint.history.capacity() <= 2);
        assert_eq!(checkpoint.claimed_at_ms, Some(100));
        assert_eq!(checkpoint.until_ms, Some(121));
        Ok(())
    }

    #[test]
    fn queue_limits_reused_for_two_queues_by_value() -> Result<(), SweepError> {
        let limits = QueueLimits::new(1, 0, 32);
        let first = QueueState::new_with_byte_limit(b"sweep", limits)?;
        let second = QueueState::new_with_byte_limit(b"sweep", limits)?;
        assert_eq!(first.max_scopes, second.max_scopes);
        assert_eq!(first.max_tokens, second.max_tokens);
        assert_eq!(first.max_bytes, second.max_bytes);
        Ok(())
    }
}
