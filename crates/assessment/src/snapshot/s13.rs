mod child_budget;
mod decision;
mod lease;
mod manifest;
#[cfg(kani)]
mod proofs;
mod transition;

use std::collections::{BTreeMap, BTreeSet};

pub use child_budget::{
    PageCommitError, PageStaging, StagedPage, commit, commit_charged_page,
    commit_staged_charged_page, commit_with_children, prepare_page_staging,
};
pub use decision::{Claim, Committed, MAX_TOKEN_BYTES, Outcome};
pub use lease::{release, renew};
pub use transition::{claim, claimable, settle_complete, settle_partial};

pub const MAX_SWEEP_BYTES: usize = 128;
pub const MAX_SCOPE_BYTES: usize = 16_384;
pub const MAX_BINDINGS_BYTES: usize = 1_048_576;
pub const MAX_CONTEXT_BYTES: usize = 1_048_576;

const DEFAULT_QUEUE_BYTES: usize = 536_870_912 / 3;
const MAX_INCOMING_CHILD_BYTES: usize = 67_108_864;
const DIGEST_BYTES: usize = std::mem::size_of::<[u8; 32]>();
const RETAINED_CAPACITY_FACTOR: usize = 2;

type Scopes = BTreeMap<Vec<u8>, ScopeState>;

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

#[derive(Debug)]
pub struct RestoreManifest<'a> {
    pub scopes: &'a BTreeSet<&'a [u8]>,
    pub history_len: usize,
    pub logical_bytes: usize,
    pub digest: [u8; 32],
}

impl<'a> QueueState<'a> {
    pub fn new(sweep: &'a [u8], max_scopes: usize, max_tokens: usize) -> Result<Self, SweepError> {
        Self::new_with_byte_limit(sweep, max_scopes, max_tokens, DEFAULT_QUEUE_BYTES)
    }

    pub fn new_with_byte_limit(
        sweep: &'a [u8],
        max_scopes: usize,
        max_tokens: usize,
        max_bytes: usize,
    ) -> Result<Self, SweepError> {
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
        max_scopes: usize,
        max_tokens: usize,
        max_bytes: usize,
        catalog: [u8; 32],
    ) -> Result<Self, SweepError> {
        let mut queue = Self::new_with_byte_limit(sweep, max_scopes, max_tokens, max_bytes)?;
        queue.catalog = Some(catalog);
        Ok(queue)
    }

    pub fn catalog_digest(&self) -> Option<&[u8; 32]> {
        self.catalog.as_ref()
    }

    #[cfg(kani)]
    fn restore<'b>(
        sweep: &'a [u8],
        max_scopes: usize,
        max_tokens: usize,
        scopes: impl IntoIterator<Item = ScopeCheckpoint<'b>>,
    ) -> Result<Self, SweepError> {
        Self::restore_with_byte_limit(sweep, max_scopes, max_tokens, DEFAULT_QUEUE_BYTES, scopes)
    }

    pub fn restore_checked<'b>(
        sweep: &'a [u8],
        max_scopes: usize,
        max_tokens: usize,
        max_bytes: usize,
        manifest: RestoreManifest<'_>,
        scopes: impl IntoIterator<Item = ScopeCheckpoint<'b>>,
    ) -> Result<Self, SweepError> {
        Self::restore_with_catalog(
            sweep, max_scopes, max_tokens, max_bytes, None, manifest, scopes,
        )
    }

    pub fn restore_with_catalog<'b>(
        sweep: &'a [u8],
        max_scopes: usize,
        max_tokens: usize,
        max_bytes: usize,
        catalog: Option<[u8; 32]>,
        manifest: RestoreManifest<'_>,
        scopes: impl IntoIterator<Item = ScopeCheckpoint<'b>>,
    ) -> Result<Self, SweepError> {
        manifest::validate_restore_limits(&manifest, max_scopes, max_tokens, max_bytes)?;
        let mut queue = Self::new_with_byte_limit(
            sweep,
            manifest.scopes.len(),
            manifest.history_len,
            manifest.logical_bytes,
        )?;
        queue.catalog = catalog;
        for checkpoint in scopes {
            let scope = checkpoint.identity.scope();
            if !manifest.scopes.contains(scope) {
                return Err(SweepError::CheckpointMismatch);
            }
            queue
                .restore_scope(checkpoint)
                .map_err(|error| match error {
                    SweepError::HistoryLimit | SweepError::ByteLimit => {
                        SweepError::CheckpointMismatch
                    }
                    other => other,
                })?;
        }
        if queue.tokens != manifest.history_len
            || queue.bytes != manifest.logical_bytes
            || !queue
                .scopes
                .keys()
                .map(Vec::as_slice)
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
        max_scopes: usize,
        max_tokens: usize,
        max_bytes: usize,
        scopes: impl IntoIterator<Item = ScopeCheckpoint<'b>>,
    ) -> Result<Self, SweepError> {
        let mut queue = Self::new_with_byte_limit(sweep, max_scopes, max_tokens, max_bytes)?;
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
            scope,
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

    pub fn seed_with_token(
        &mut self,
        identity: ScopeIdentity,
        token: Option<Vec<u8>>,
    ) -> Result<(), SweepError> {
        validate_token(token.as_deref())?;
        if self.scopes.contains_key(identity.scope()) {
            return Ok(());
        }
        if !self.scopes.is_empty() && self.inactive == self.scopes.len() {
            return Err(SweepError::Drained);
        }
        let (scope, state) = Seed { identity, token }.into_scope();
        self.insert_scope(scope, state)
    }

    fn insert_scope(&mut self, scope: Vec<u8>, mut state: ScopeState) -> Result<(), SweepError> {
        if self.scopes.contains_key(&scope) {
            return Err(SweepError::DuplicateScope);
        }
        if self.scopes.len() >= self.max_scopes {
            return Err(SweepError::ScopeLimit);
        }
        validate_identity_parts(&scope, &state.bindings, &state.context)?;
        let bytes = state.charge_bytes(&scope, self.bytes, self.max_bytes)?;
        if !state
            .history
            .windows(2)
            .all(|pair| matches!(pair, [first, second] if first < second))
        {
            return Err(SweepError::InvalidCheckpoint);
        }
        let scope = try_compact_capacity(scope)?;
        state.compact_on_admission()?;
        self.inactive = self
            .inactive
            .saturating_add(usize::from(state.unavailable || state.outcome.is_some()));
        self.scopes.insert(scope, state);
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
            if self.scopes.contains_key(scope) || staged.contains_key(scope) {
                continue;
            }
            if staged.len() >= remaining {
                return Err(SweepError::ScopeLimit);
            }
            let (scope, mut state) = child.into_scope();
            validate_identity_parts(&scope, &state.bindings, &state.context)?;
            retained_bytes = state.charge_bytes(&scope, retained_bytes, self.max_bytes)?;
            let scope = try_compact_capacity(scope)?;
            state.compact_on_admission()?;
            staged.insert(scope, state);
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
        let bytes = add_bytes(bytes, slice_bytes(next), self.max_bytes)?;
        add_bytes(bytes, digest_bytes, self.max_bytes)
    }

    pub fn logical_bytes(&self) -> usize {
        self.bytes
    }

    pub fn checkpoint_digest(&self) -> [u8; 32] {
        manifest::checkpoint_digest(self.sweep, self.catalog_digest(), &self.scopes)
    }

    pub fn sweep(&self) -> &'a [u8] {
        self.sweep
    }

    pub fn scope(&self, scope: &[u8]) -> Option<&ScopeState> {
        self.scopes.get(scope)
    }

    pub fn history_len(&self) -> usize {
        self.tokens
    }

    pub fn into_scopes(self) -> impl Iterator<Item = ScopeCheckpoint<'a>> + 'a {
        let sweep = self.sweep;
        self.scopes
            .into_iter()
            .map(move |(scope, state)| ScopeCheckpoint {
                sweep,
                identity: ScopeIdentity {
                    scope,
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

impl Seed {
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

    fn into_scope(self) -> (Vec<u8>, ScopeState) {
        let ScopeIdentity {
            scope,
            bindings,
            context,
            unavailable,
        } = self.identity;
        (
            scope,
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

#[derive(Debug)]
pub struct ScopeIdentity {
    scope: Vec<u8>,
    bindings: Vec<u8>,
    context: Vec<u8>,
    unavailable: bool,
}

impl PartialEq for ScopeIdentity {
    fn eq(&self, other: &Self) -> bool {
        self.scope == other.scope
            && self.bindings == other.bindings
            && self.context == other.context
    }
}

impl Eq for ScopeIdentity {}

impl ScopeIdentity {
    pub fn new(scope: Vec<u8>, bindings: Vec<u8>, context: Vec<u8>) -> Result<Self, SweepError> {
        validate_identity_parts(&scope, &bindings, &context)?;
        Ok(Self {
            scope: try_compact_capacity(scope)?,
            bindings: try_compact_capacity(bindings)?,
            context: try_compact_capacity(context)?,
            unavailable: false,
        })
    }

    pub fn scope(&self) -> &[u8] {
        &self.scope
    }

    pub fn bindings(&self) -> &[u8] {
        &self.bindings
    }

    pub fn context(&self) -> &[u8] {
        &self.context
    }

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

#[derive(Debug, Default, PartialEq, Eq)]
pub struct LeaseIdentity<'a> {
    pub sweep: &'a [u8],
    pub scope: &'a [u8],
    pub bindings: &'a [u8],
    pub context: &'a [u8],
    pub generation: i64,
    pub token: Option<&'a [u8]>,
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

#[derive(Debug, PartialEq, Eq)]
pub struct ScopeState {
    bindings: Vec<u8>,
    context: Vec<u8>,
    generation: i64,
    token: Option<Vec<u8>>,
    claimed_at_ms: Option<i64>,
    until_ms: Option<i64>,
    history: Vec<[u8; 32]>,
    outcome: Option<Outcome>,
    unavailable: bool,
    prefix_complete: bool,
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

    fn record_digest(&mut self, index: usize, digest: [u8; 32]) -> Result<(), SweepError> {
        let len = self.history.len();
        let needs_growth = len == self.history.capacity();
        if needs_growth {
            self.history
                .try_reserve_exact(len.max(1))
                .map_err(|_| SweepError::HistoryAllocation)?;
        }
        self.history.insert(index, digest);
        Ok(())
    }

    fn charge_bytes(&self, scope: &[u8], total: usize, limit: usize) -> Result<usize, SweepError> {
        let history_bytes = self
            .history
            .len()
            .checked_mul(DIGEST_BYTES)
            .ok_or(SweepError::ByteLimit)?;
        [
            scope.len(),
            self.bindings.len(),
            self.context.len(),
            slice_bytes(self.token()),
            history_bytes,
        ]
        .into_iter()
        .try_fold(total, |bytes, len| add_bytes(bytes, len, limit))
    }

    pub fn bindings(&self) -> &[u8] {
        &self.bindings
    }

    pub fn context(&self) -> &[u8] {
        &self.context
    }

    pub fn history(&self) -> &[[u8; 32]] {
        &self.history
    }

    pub fn generation(&self) -> i64 {
        self.generation
    }

    pub fn token(&self) -> Option<&[u8]> {
        self.token.as_deref()
    }

    pub fn claimed_at_ms(&self) -> Option<i64> {
        self.claimed_at_ms
    }

    pub fn until_ms(&self) -> Option<i64> {
        self.until_ms
    }

    pub fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }

    pub fn prefix_complete(&self) -> bool {
        self.prefix_complete
    }

    pub fn is_unavailable(&self) -> bool {
        self.unavailable
    }

    pub fn history_len(&self) -> usize {
        self.history.len()
    }
}

pub(super) fn try_compact_capacity<T>(values: Vec<T>) -> Result<Vec<T>, SweepError> {
    if values
        .len()
        .checked_mul(RETAINED_CAPACITY_FACTOR)
        .is_some_and(|limit| values.capacity() <= limit)
    {
        return Ok(values);
    }
    let mut compacted = Vec::new();
    compacted
        .try_reserve_exact(values.len())
        .map_err(|_| SweepError::HistoryAllocation)?;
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
        LeaseIdentity, Page, QueueState, RestoreManifest, ScopeCheckpoint, ScopeIdentity,
        SweepError, claim, commit,
    };

    fn oversized_bytes() -> Vec<u8> {
        let mut bytes = Vec::with_capacity(256);
        bytes.push(7);
        bytes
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
                if let (Some(start), Some(end)) = (start, end) {
                    claim(&mut source, &[7], start, end - start)?;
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
                QueueState::restore_checked(sweep, 1, 0, usize::MAX, manifest, source.into_scopes())
            } else {
                QueueState::restore_checked(
                    sweep,
                    1,
                    0,
                    usize::MAX,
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
                let restored = restored?;
                let state = restored.scope(&[7]).ok_or(SweepError::InvalidCheckpoint)?;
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
                max_scopes,
                max_tokens,
                max_bytes,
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
                max_scopes,
                0,
                max_bytes,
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
            1,
            0,
            7,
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
        let oversized = original.into_scopes().map(|mut checkpoint| {
            checkpoint.identity.bindings.push(1);
            checkpoint
        });
        let result = QueueState::restore_checked(b"sweep", 1, 0, 8, manifest, oversized);
        assert!(matches!(result, Err(SweepError::CheckpointMismatch)));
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
            1,
            0,
            7,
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
            1,
            1,
            manifest.logical_bytes,
            manifest,
            checkpoints,
        )?;
        let mut checkpoints = restored.into_scopes();
        let checkpoint = checkpoints.next().ok_or(SweepError::InvalidCheckpoint)?;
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
}
