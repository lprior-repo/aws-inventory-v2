mod checkpoint;
#[path = "s15/decision.rs"]
mod decision;
pub use checkpoint::SnapshotCheckpointCodecError;
#[cfg(kani)]
mod proofs;

use decision::{
    ChildAction, ChildAdmission, ContinuationAdmission, CursorInput, PageAction, Progress,
    child_update_transition, commit_page_history, completion_is_ready, completion_valid,
    prepare_page_transition,
};

use inventory_core::catalog::runtime::{PagePlan, TokenType};
use inventory_core::inventory::{Observation, ResourceKey, ScopeKey};
use inventory_core::record::{
    ContentHash, Exclusions, FieldId, KeyRef, MapRef, Record, RecordError, ValueRef,
};
use minicbor::Decoder;

pub use decision::{ChildEvidence, ChildReadiness};

pub const MAX_EXPECTED_CHILDREN: usize = decision::MAX_CHILDREN;
pub const MAX_CONTINUATION_BYTES: usize = decision::MAX_CURSOR_BYTES;
pub const MAX_PAGE_RETRIES: u8 = decision::MAX_RETRIES;
pub const MAX_ACCEPTED_PAGES: usize = decision::MAX_PAGES;
pub use checkpoint::MAX_SNAPSHOT_CHECKPOINT_BYTES;

const SWEEP_PAGES: u32 = 65_530;
const SWEEP_CURRENT: u32 = 65_532;
const SWEEP_PARTIAL: u32 = 65_533;
const MAX_SWEEP_REQUEST_BYTES: usize = 65_000;

record! {
    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct SourceObservationKey {
        resource: ResourceKey => borrow &ResourceKey,
        content_hash: ContentHash => value,
    }
}

impl PartialOrd for SourceObservationKey {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for SourceObservationKey {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.resource.cmp(&other.resource).then_with(|| {
            self.content_hash
                .as_bytes()
                .cmp(other.content_hash.as_bytes())
        })
    }
}
impl SourceObservationKey {
    #[must_use]
    pub fn from_observation(observation: &Observation) -> Self {
        Self {
            resource: observation.key().clone(),
            content_hash: observation.content_hash(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionStatus {
    InProgress,
    WaitingForChildren,
    Complete,
    Incomplete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageProgress {
    Retry { retries_remaining: u8 },
    Advanced { accepted_pages: usize },
    WaitingForChildren { accepted_pages: usize },
    Complete { accepted_pages: usize },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SnapshotError {
    #[error("expected child count exceeds the bound")]
    TooManyChildren,
    #[error("expected child plan is unavailable or incomplete")]
    ChildPlanUnavailable,
    #[error("snapshot allocation failed")]
    Allocation,
    #[error("page source observation does not match the session")]
    SourceMismatch,
    #[error("page cursor does not match the queued continuation")]
    CursorMismatch,
    #[error("page continuation shape is inconsistent")]
    InvalidShape,
    #[error("accepted page count exceeds the bound")]
    PageLimit,
    #[error("continuation checkpoint is invalid, partial, or does not match its request digest")]
    InvalidCursor,
    #[error("page plan has invalid continuation token paths or types")]
    InvalidPagePlan,
    #[error("continuation cursor repeats an earlier cursor")]
    CursorLoop,
    #[error("page evidence retry budget is exhausted")]
    RetryExhausted,
    #[error("page child is not expected for this source observation")]
    ChildMismatch,
    #[error("child update count exceeds the bound")]
    ChildLimit,
    #[error("snapshot session is already terminal")]
    AlreadyFinished,
    #[error("no publication is awaiting acknowledgement")]
    PublicationNotPending,
    #[error("published native child scopes conflict within this pending source mapping")]
    PublicationScopeConflict,
    #[error("snapshot session is blocked after invalid evidence")]
    Blocked,
    #[error("snapshot checkpoint is inconsistent or invalid")]
    InvalidCheckpoint,
}

impl SnapshotError {
    fn checkpoint_failure<T>(self, allocation: T, invalid: T) -> T {
        match self {
            Self::Allocation => allocation,
            Self::TooManyChildren
            | Self::ChildPlanUnavailable
            | Self::SourceMismatch
            | Self::CursorMismatch
            | Self::InvalidShape
            | Self::PageLimit
            | Self::InvalidCursor
            | Self::InvalidPagePlan
            | Self::CursorLoop
            | Self::RetryExhausted
            | Self::ChildMismatch
            | Self::ChildLimit
            | Self::AlreadyFinished
            | Self::PublicationNotPending
            | Self::PublicationScopeConflict
            | Self::Blocked
            | Self::InvalidCheckpoint => invalid,
        }
    }
}

struct ChildState {
    key: ScopeKey,
    readiness: ChildReadiness,
}

pub enum ExpectedChildPlan<'a> {
    Complete(&'a [ScopeKey]),
    Unavailable,
}

pub struct ChildUpdate<'a> {
    pub source: &'a SourceObservationKey,
    pub child: &'a ScopeKey,
    pub evidence: ChildEvidence,
}

pub struct SourcePage<'a> {
    pub source: &'a SourceObservationKey,
    pub cursor: Option<&'a [u8]>,
    pub continuation_digest: Option<[u8; 32]>,
    pub next_cursor: Option<&'a [u8]>,
    pub next_continuation_digest: Option<[u8; 32]>,
    pub children: &'a [ChildUpdate<'a>],
    pub evidence_verified: bool,
    pub done: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ChildPublication<'a> {
    pub source: &'a SourceObservationKey,
    pub children: Vec<&'a ScopeKey>,
}

impl ChildPublication<'_> {
    read_fields! {
        value source: &SourceObservationKey;
        borrow children: &[&ScopeKey];
    }

    pub fn validate_source_mapping(
        &self,
        prior: &[(ScopeKey, SourceObservationKey)],
    ) -> Result<(), SnapshotError> {
        for child in &self.children {
            if prior
                .iter()
                .any(|(scope, source)| scope == *child && source != self.source)
            {
                return Err(SnapshotError::PublicationScopeConflict);
            }
        }
        Ok(())
    }

    pub fn native_children(&self) -> Result<Vec<ScopeKey>, SnapshotError> {
        let mut scopes = crate::try_vec_exact(self.children.len(), SnapshotError::Allocation)?;
        for child in &self.children {
            scopes.push(SnapshotSession::own_child_key(child)?);
        }
        scopes.sort_unstable();
        scopes.dedup();
        Ok(scopes)
    }

    pub fn qualified_seeds(&self) -> Result<Vec<super::s13::Seed>, super::s13::SweepError> {
        let mut seeds = Vec::new();
        seeds
            .try_reserve_exact(self.children.len())
            .map_err(|_| super::s13::SweepError::HistoryAllocation)?;
        for child in &self.children {
            seeds.push(super::s13::Seed::for_publication(self, child)?);
        }
        Ok(seeds)
    }
}

impl PartialEq<Vec<&ScopeKey>> for ChildPublication<'_> {
    fn eq(&self, other: &Vec<&ScopeKey>) -> bool {
        self.children == *other
    }
}

pub struct SnapshotSession {
    source: SourceObservationKey,
    children: Vec<ChildState>,
    request_tokens: Option<RequestTokenPlans>,
    current_cursor: Vec<u8>,
    current_continuation_digest: Option<[u8; 32]>,
    seen_continuation_digests: Vec<[u8; 32]>,
    publication_offered: bool,
    publication_acknowledged: bool,
    progress: Progress,
}

pub struct SnapshotCheckpoint {
    source: SourceObservationKey,
    children: Vec<ChildState>,
    request_tokens: Option<RequestTokenPlans>,
    current_cursor: Vec<u8>,
    current_continuation_digest: Option<[u8; 32]>,
    seen_continuation_digests: Vec<[u8; 32]>,
    publication_offered: bool,
    publication_acknowledged: bool,
    progress: Progress,
}

impl SnapshotCheckpoint {
    fn validate(&self) -> Result<(), SnapshotError> {
        if self.children.len() > MAX_EXPECTED_CHILDREN
            || self.progress.accepted_pages > MAX_ACCEPTED_PAGES
            || self.progress.retries_remaining > MAX_PAGE_RETRIES
            || (self.progress.terminal && self.progress.blocked)
            || (self.progress.terminal
                && (self.progress.accepted_pages == 0
                    || self.progress.retries_remaining != MAX_PAGE_RETRIES))
        {
            return Err(SnapshotError::InvalidCheckpoint);
        }
        for pair in self.children.windows(2) {
            if let [first, second] = pair
                && first.key >= second.key
            {
                return Err(SnapshotError::InvalidCheckpoint);
            }
        }
        self.validate_cursor_history()?;
        self.validate_publication()
    }

    fn validate_cursor_history(&self) -> Result<(), SnapshotError> {
        let history_len = if self.progress.terminal {
            self.progress.accepted_pages.checked_sub(1)
        } else if self.progress.accepted_pages < MAX_ACCEPTED_PAGES {
            Some(self.progress.accepted_pages)
        } else {
            None
        };
        if history_len != Some(self.seen_continuation_digests.len())
            || self
                .seen_continuation_digests
                .iter()
                .enumerate()
                .any(|(index, digest)| {
                    self.seen_continuation_digests
                        .get(..index)
                        .is_some_and(|prior| prior.contains(digest))
                })
        {
            return Err(SnapshotError::InvalidCheckpoint);
        }
        match (self.progress.terminal, self.progress.accepted_pages) {
            (true, _)
                if self.current_cursor.is_empty() && self.current_continuation_digest.is_none() => {
            }
            (false, 0)
                if self.current_cursor.is_empty() && self.current_continuation_digest.is_none() => {
            }
            (false, accepted_pages) if accepted_pages > 0 => {
                let Some(digest) = self.current_continuation_digest else {
                    return Err(SnapshotError::InvalidCheckpoint);
                };
                if self.current_cursor.is_empty()
                    || self.seen_continuation_digests.last() != Some(&digest)
                {
                    return Err(SnapshotError::InvalidCheckpoint);
                }
                let verified_pages = verify_sweep_checkpoint(
                    &self.current_cursor,
                    digest,
                    self.request_tokens.as_ref(),
                )
                .map_err(|error| {
                    error.checkpoint_failure(
                        SnapshotError::Allocation,
                        SnapshotError::InvalidCheckpoint,
                    )
                })?;
                if u32::try_from(accepted_pages).ok() != Some(verified_pages) {
                    return Err(SnapshotError::InvalidCheckpoint);
                }
            }
            _ => return Err(SnapshotError::InvalidCheckpoint),
        }
        Ok(())
    }

    fn validate_publication(&self) -> Result<(), SnapshotError> {
        if self.publication_acknowledged && !self.publication_offered {
            return Err(SnapshotError::InvalidCheckpoint);
        }
        let all_children_ready = self
            .children
            .iter()
            .all(|child| child.readiness == ChildReadiness::Ready);
        if self.publication_offered && (!completion_valid(self.progress) || !all_children_ready) {
            return Err(SnapshotError::InvalidCheckpoint);
        }
        Ok(())
    }

    fn matches_children(&self, expected: &[ScopeKey]) -> Result<bool, SnapshotError> {
        if expected.len() > MAX_EXPECTED_CHILDREN {
            return Err(SnapshotError::TooManyChildren);
        }
        let mut sorted = crate::try_vec_exact(expected.len(), SnapshotError::Allocation)?;
        sorted.extend(expected.iter());
        sorted.sort_unstable();
        sorted.dedup();
        Ok(sorted.len() == self.children.len()
            && sorted
                .iter()
                .zip(&self.children)
                .all(|(item_expected, actual)| *item_expected == &actual.key))
    }
}

fn clone_children(children: &[ChildState]) -> Result<Vec<ChildState>, SnapshotError> {
    let mut cloned = crate::try_vec_exact(children.len(), SnapshotError::Allocation)?;
    for child in children {
        cloned.push(ChildState {
            key: SnapshotSession::own_child_key(&child.key)?,
            readiness: child.readiness,
        });
    }
    Ok(cloned)
}

fn clone_slice<T: Copy>(values: &[T]) -> Result<Vec<T>, SnapshotError> {
    let mut cloned = crate::try_vec_exact(values.len(), SnapshotError::Allocation)?;
    cloned.extend_from_slice(values);
    Ok(cloned)
}
impl SnapshotSession {
    pub fn new(
        source: SourceObservationKey,
        expected_plan: ExpectedChildPlan<'_>,
    ) -> Result<Self, SnapshotError> {
        Self::new_inner(source, expected_plan, None)
    }

    fn new_inner(
        source: SourceObservationKey,
        expected_plan: ExpectedChildPlan<'_>,
        page_plan: Option<&PagePlan>,
    ) -> Result<Self, SnapshotError> {
        let expected_children = match expected_plan {
            ExpectedChildPlan::Complete(children) => children,
            ExpectedChildPlan::Unavailable => return Err(SnapshotError::ChildPlanUnavailable),
        };
        let request_tokens = page_plan.map(request_token_plan).transpose()?;
        if expected_children.len() > MAX_EXPECTED_CHILDREN {
            return Err(SnapshotError::TooManyChildren);
        }
        let mut children =
            crate::try_vec_exact(expected_children.len(), SnapshotError::Allocation)?;
        for key in expected_children {
            children.push(ChildState {
                key: Self::own_child_key(key)?,
                readiness: ChildReadiness::Pending,
            });
        }
        children.sort_unstable_by(|left, right| left.key.cmp(&right.key));
        children.dedup_by(|right, left| right.key == left.key);
        let seen_continuation_digests =
            crate::try_vec_exact(MAX_ACCEPTED_PAGES, SnapshotError::Allocation)?;
        Ok(Self {
            source,
            children,
            request_tokens,
            current_cursor: Vec::new(),
            current_continuation_digest: None,
            seen_continuation_digests,
            publication_offered: false,
            publication_acknowledged: false,
            progress: Progress::default(),
        })
    }

    pub fn new_with_page_plan(
        source: SourceObservationKey,
        expected_children: &[ScopeKey],
        page_plan: &PagePlan,
    ) -> Result<Self, SnapshotError> {
        Self::new_inner(
            source,
            ExpectedChildPlan::Complete(expected_children),
            Some(page_plan),
        )
    }

    pub fn checkpoint(&self) -> Result<SnapshotCheckpoint, SnapshotError> {
        let checkpoint = SnapshotCheckpoint {
            source: self.source.clone(),
            children: clone_children(&self.children)?,
            request_tokens: self.request_tokens,
            current_cursor: clone_slice(&self.current_cursor)?,
            current_continuation_digest: self.current_continuation_digest,
            seen_continuation_digests: clone_slice(&self.seen_continuation_digests)?,
            publication_offered: self.publication_offered,
            publication_acknowledged: self.publication_acknowledged,
            progress: self.progress,
        };
        checkpoint.validate()?;
        Ok(checkpoint)
    }

    pub fn restore(
        checkpoint: &SnapshotCheckpoint,
        source: &SourceObservationKey,
        expected_plan: ExpectedChildPlan<'_>,
    ) -> Result<Self, SnapshotError> {
        checkpoint.validate()?;
        if source != &checkpoint.source {
            return Err(SnapshotError::SourceMismatch);
        }
        let expected_children = match expected_plan {
            ExpectedChildPlan::Complete(children) => children,
            ExpectedChildPlan::Unavailable => return Err(SnapshotError::ChildPlanUnavailable),
        };
        if !checkpoint.matches_children(expected_children)? {
            return Err(SnapshotError::ChildMismatch);
        }
        Ok(Self {
            source: checkpoint.source.clone(),
            children: clone_children(&checkpoint.children)?,
            request_tokens: checkpoint.request_tokens,
            current_cursor: clone_slice(&checkpoint.current_cursor)?,
            current_continuation_digest: checkpoint.current_continuation_digest,
            seen_continuation_digests: clone_slice(&checkpoint.seen_continuation_digests)?,
            publication_offered: checkpoint.publication_offered,
            publication_acknowledged: checkpoint.publication_acknowledged,
            progress: checkpoint.progress,
        })
    }

    #[must_use]
    pub fn accepted_pages(&self) -> usize {
        self.progress.accepted_pages
    }

    #[must_use]
    pub fn retries_remaining(&self) -> u8 {
        self.progress.retries_remaining
    }

    #[must_use]
    pub fn current_cursor(&self) -> Option<&[u8]> {
        self.current_continuation_digest
            .map(|_| self.current_cursor.as_slice())
    }

    #[must_use]
    pub fn current_continuation_digest(&self) -> Option<[u8; 32]> {
        self.current_continuation_digest
    }

    #[must_use]
    pub fn status(&self) -> SessionStatus {
        if self.progress.blocked {
            return SessionStatus::Incomplete;
        }
        if !completion_valid(self.progress) {
            return SessionStatus::InProgress;
        }
        if self
            .children
            .iter()
            .all(|child| child.readiness == ChildReadiness::Ready)
        {
            return SessionStatus::Complete;
        }
        SessionStatus::WaitingForChildren
    }

    pub fn take_publication(&mut self) -> Result<Option<ChildPublication<'_>>, SnapshotError> {
        let ready_children = self
            .children
            .iter()
            .filter(|child| child.readiness == ChildReadiness::Ready)
            .count();
        if !completion_is_ready(
            self.progress,
            ready_children,
            self.children.len(),
            self.publication_acknowledged,
        ) {
            return Ok(None);
        }
        let mut ready = crate::try_vec_exact(self.children.len(), SnapshotError::Allocation)?;
        ready.extend(self.children.iter().map(|child| &child.key));
        self.publication_offered = true;
        Ok(Some(ChildPublication {
            source: &self.source,
            children: ready,
        }))
    }

    pub fn acknowledge_publication(&mut self) -> Result<(), SnapshotError> {
        if !self.publication_offered
            || !decision::take_completion(
                self.progress,
                self.children
                    .iter()
                    .filter(|child| child.readiness == ChildReadiness::Ready)
                    .count(),
                self.children.len(),
                &mut self.publication_acknowledged,
            )
        {
            return Err(SnapshotError::PublicationNotPending);
        }
        Ok(())
    }

    #[must_use]
    pub fn child_readiness(&self, child: &ScopeKey) -> Option<ChildReadiness> {
        self.child_index(child)
            .and_then(|index| self.children.get(index))
            .map(|entry| entry.readiness)
    }

    pub fn update_children(
        &mut self,
        source: &SourceObservationKey,
        updates: &[ChildUpdate<'_>],
    ) -> Result<SessionStatus, SnapshotError> {
        if self.progress.blocked {
            return Err(SnapshotError::Blocked);
        }
        if source != &self.source {
            return self.reject(SnapshotError::SourceMismatch);
        }
        if updates.len() > MAX_EXPECTED_CHILDREN {
            return self.reject(SnapshotError::ChildLimit);
        }
        if let Err(error) = self.validate_updates(updates) {
            return self.reject(error);
        }
        if let Err(error) = self.apply_updates(updates) {
            return self.reject(error);
        }
        Ok(self.status())
    }

    pub fn accept_page(&mut self, page: SourcePage<'_>) -> Result<PageProgress, SnapshotError> {
        let (action, next_progress, admission) = self.admit_page(&page)?;
        if action == PageAction::Retry {
            self.progress = next_progress;
            return Ok(PageProgress::Retry {
                retries_remaining: self.progress.retries_remaining,
            });
        }
        if page.children.len() > MAX_EXPECTED_CHILDREN {
            return self.reject(SnapshotError::ChildLimit);
        }
        if let Err(error) = self.validate_updates(page.children) {
            return self.reject(error);
        }
        if let Some(cursor) = page.next_cursor
            && self
                .current_cursor
                .try_reserve_exact(cursor.len().saturating_sub(self.current_cursor.len()))
                .is_err()
        {
            return self.reject(SnapshotError::Allocation);
        }
        if let Err(error) = self.apply_updates(page.children) {
            return self.reject(error);
        }
        if let Some(cursor) = page.next_cursor {
            self.current_cursor.clear();
            self.current_cursor.extend_from_slice(cursor);
        } else {
            self.current_cursor = Vec::new();
        }
        commit_page_history(&mut self.seen_continuation_digests, admission);
        self.current_continuation_digest = page.next_continuation_digest;
        self.progress = next_progress;
        let accepted_pages = self.progress.accepted_pages;
        if !page.done {
            Ok(PageProgress::Advanced { accepted_pages })
        } else if self.status() == SessionStatus::Complete {
            Ok(PageProgress::Complete { accepted_pages })
        } else {
            Ok(PageProgress::WaitingForChildren { accepted_pages })
        }
    }

    fn admit_page(
        &mut self,
        page: &SourcePage<'_>,
    ) -> Result<(PageAction, Progress, Option<ContinuationAdmission>), SnapshotError> {
        let current = self.current_continuation_digest;
        let cursor_matches = page.continuation_digest == current
            && page.cursor == current.map(|_| self.current_cursor.as_slice());
        let cursor = CursorInput {
            cursor_matches,
            done: page.done,
            next_cursor_bytes: page.next_cursor.map(<[u8]>::len),
            next_digest: page.next_continuation_digest,
            seen_digests: &self.seen_continuation_digests,
        };
        let (action, next_seen, next_progress, admission) = prepare_page_transition(
            self.progress,
            page.source == &self.source,
            cursor,
            page.evidence_verified,
        );
        match action {
            PageAction::Blocked => return Err(SnapshotError::Blocked),
            PageAction::AlreadyFinished => return Err(SnapshotError::AlreadyFinished),
            PageAction::SourceMismatch => return self.reject(SnapshotError::SourceMismatch),
            PageAction::CursorMismatch => return self.reject(SnapshotError::CursorMismatch),
            PageAction::InvalidShape => return self.reject(SnapshotError::InvalidShape),
            PageAction::PageLimit => return self.reject(SnapshotError::PageLimit),
            PageAction::InvalidCursor if !next_seen => {
                return self.reject(SnapshotError::InvalidCursor);
            }
            PageAction::RetryExhausted => return self.reject(SnapshotError::RetryExhausted),
            PageAction::InvalidCursor
            | PageAction::Retry
            | PageAction::Continue
            | PageAction::Complete => {}
        }
        if let Some((checkpoint, digest)) = page.next_cursor.zip(page.next_continuation_digest) {
            let checkpoint_pages =
                match verify_sweep_checkpoint(checkpoint, digest, self.request_tokens.as_ref()) {
                    Ok(pages) => pages,
                    Err(error) => return self.reject(error),
                };
            if action == PageAction::Continue
                && u32::try_from(next_progress.accepted_pages).ok() != Some(checkpoint_pages)
            {
                return self.reject(SnapshotError::InvalidCursor);
            }
        }
        if action == PageAction::InvalidCursor {
            return self.reject(SnapshotError::CursorLoop);
        }
        Ok((action, next_progress, admission))
    }

    fn validate_updates(&self, updates: &[ChildUpdate<'_>]) -> Result<(), SnapshotError> {
        for update in updates {
            if update.source != &self.source || self.child_index(update.child).is_none() {
                return Err(SnapshotError::ChildMismatch);
            }
        }
        Ok(())
    }

    fn apply_updates(&mut self, updates: &[ChildUpdate<'_>]) -> Result<(), SnapshotError> {
        for update in updates {
            let Some(index) = self.child_index(update.child) else {
                return Err(SnapshotError::ChildMismatch);
            };
            let children_len = self.children.len();
            let Some(child) = self.children.get_mut(index) else {
                return Err(SnapshotError::ChildMismatch);
            };
            let (action, readiness) = child_update_transition(
                ChildAdmission {
                    source_matches: update.source == &self.source,
                    child_index: index,
                    children_len,
                },
                child.readiness,
                update.evidence,
            );
            if action == ChildAction::Reject {
                return Err(SnapshotError::ChildMismatch);
            }
            child.readiness = readiness;
        }
        Ok(())
    }

    fn child_index(&self, child: &ScopeKey) -> Option<usize> {
        self.children
            .binary_search_by(|entry| entry.key.cmp(child))
            .ok()
    }

    fn own_child_key(key: &ScopeKey) -> Result<ScopeKey, SnapshotError> {
        let mut owned = ScopeKey::new(
            key.account().clone(),
            key.region().clone(),
            key.service().clone(),
            key.operation().clone(),
            key.parent().cloned(),
        )
        .map_err(|_| SnapshotError::ChildMismatch)?;
        if let Some(branch) = key.branch() {
            let mut text = String::new();
            text.try_reserve_exact(branch.len())
                .map_err(|_| SnapshotError::Allocation)?;
            text.push_str(branch);
            owned = owned
                .with_branch(text)
                .map_err(|_| SnapshotError::ChildMismatch)?;
        }
        if let Some(context) = key.context() {
            owned = owned.with_context(context);
        }
        Ok(owned)
    }

    fn reject<T>(&mut self, error: SnapshotError) -> Result<T, SnapshotError> {
        if !self.progress.terminal && !self.progress.blocked {
            self.progress = decision::invalidate_progress(self.progress);
        }
        Err(error)
    }
}

#[derive(Clone, Copy)]
struct RequestTokenPlan {
    path: [Option<FieldId>; 8],
    path_len: usize,
    value_type: TokenType,
    optional: bool,
}

#[derive(Clone, Copy)]
struct RequestTokenPlans {
    entries: [Option<RequestTokenPlan>; 8],
    len: usize,
}

fn request_token_plan(page_plan: &PagePlan) -> Result<RequestTokenPlans, SnapshotError> {
    if page_plan.tokens.len() > 8
        || (!page_plan.tokens.is_empty() && page_plan.tokens.iter().all(|token| token.optional))
        || page_plan
            .tokens
            .iter()
            .any(|token| token.request_path.is_empty() || token.request_path.len() > 8)
    {
        return Err(SnapshotError::InvalidPagePlan);
    }
    for (index, token) in page_plan.tokens.iter().enumerate() {
        if page_plan.tokens.iter().take(index).any(|previous| {
            previous.request_path.starts_with(&token.request_path)
                || token.request_path.starts_with(&previous.request_path)
        }) {
            return Err(SnapshotError::InvalidPagePlan);
        }
    }
    let mut tokens = [None; 8];
    for (slot, token) in tokens.iter_mut().zip(&page_plan.tokens) {
        let mut path = [None; 8];
        for (entry, field) in path.iter_mut().zip(token.request_path.iter().copied()) {
            *entry = Some(field);
        }
        *slot = Some(RequestTokenPlan {
            path,
            path_len: token.request_path.len(),
            value_type: token.value_type,
            optional: token.optional,
        });
    }
    Ok(RequestTokenPlans {
        entries: tokens,
        len: page_plan.tokens.len(),
    })
}

fn verify_sweep_checkpoint(
    checkpoint: &[u8],
    digest: [u8; 32],
    tokens: Option<&RequestTokenPlans>,
) -> Result<u32, SnapshotError> {
    let (pages, request) =
        sweep_checkpoint_request(checkpoint).ok_or(SnapshotError::InvalidCursor)?;
    let map = MapRef::from_container_bytes(request, MAX_SWEEP_REQUEST_BYTES)
        .map_err(|error| checkpoint_error(&error))?;
    validate_sweep_request(map, tokens)?;
    let resolved_request = Record::from_map_ref(map).map_err(|error| checkpoint_error(&error))?;
    let actual = resolved_request
        .content_hash(&Exclusions::none())
        .map_err(|error| checkpoint_error(&error))?;
    if actual.as_bytes() != &digest {
        return Err(SnapshotError::InvalidCursor);
    }
    Ok(pages)
}

fn validate_sweep_request(
    request: MapRef<'_>,
    tokens: Option<&RequestTokenPlans>,
) -> Result<(), SnapshotError> {
    let Some(present_tokens) = tokens else {
        let leaves = validate_unplanned_request_map(request)?;
        return if leaves == 0 {
            Err(SnapshotError::InvalidCursor)
        } else {
            Ok(())
        };
    };
    let leaves = validate_sweep_request_map(request, present_tokens)?;
    if leaves == 0 {
        return Err(SnapshotError::InvalidCursor);
    }
    for token in present_tokens
        .entries
        .iter()
        .flatten()
        .filter(|token| !token.optional)
    {
        let Some(value) = sweep_request_value(request, token)? else {
            return Err(SnapshotError::InvalidCursor);
        };
        if !token_value_matches(&value, token.value_type) {
            return Err(SnapshotError::InvalidCursor);
        }
    }
    Ok(())
}

struct UnplannedWalk<'a> {
    pending: Vec<(MapRef<'a>, usize)>,
    leaves: usize,
}

impl<'a> UnplannedWalk<'a> {
    fn new(map: MapRef<'a>) -> Result<Self, SnapshotError> {
        let mut pending = crate::try_vec_exact(8, SnapshotError::Allocation)?;
        validate_child_shape(map, 0)?;
        pending.push((map, 0));
        Ok(Self { pending, leaves: 0 })
    }

    fn run(mut self) -> Result<usize, SnapshotError> {
        while let Some((map, depth)) = self.pending.pop() {
            self.visit(map, depth)?;
        }
        Ok(self.leaves)
    }

    fn visit(&mut self, map: MapRef<'a>, depth: usize) -> Result<(), SnapshotError> {
        for entry in map.try_iter().map_err(|error| checkpoint_error(&error))? {
            let (key, value) = entry.map_err(|error| checkpoint_error(&error))?;
            self.entry(key, value, depth)?;
        }
        Ok(())
    }

    fn entry(
        &mut self,
        key: KeyRef<'a>,
        value: ValueRef<'a>,
        depth: usize,
    ) -> Result<(), SnapshotError> {
        if !matches!(key, KeyRef::Field(_)) {
            return Err(SnapshotError::InvalidCursor);
        }
        match value {
            ValueRef::Text(text_value) if !text_value.is_empty() => self.count_leaf(),
            ValueRef::Int(_) | ValueRef::Bool(_) => self.count_leaf(),
            ValueRef::Map(child) => self.descend(child, depth),
            ValueRef::Null
            | ValueRef::Text(_)
            | ValueRef::Float(_)
            | ValueRef::Bytes(_)
            | ValueRef::Time(_)
            | ValueRef::List(_) => Err(SnapshotError::InvalidCursor),
        }
    }

    fn count_leaf(&mut self) -> Result<(), SnapshotError> {
        self.leaves = self
            .leaves
            .checked_add(1)
            .ok_or(SnapshotError::InvalidCursor)?;
        Ok(())
    }

    fn descend(&mut self, child: MapRef<'a>, depth: usize) -> Result<(), SnapshotError> {
        let next_depth = depth.checked_add(1).ok_or(SnapshotError::InvalidCursor)?;
        validate_child_shape(child, next_depth)?;
        self.pending
            .try_reserve(1)
            .map_err(|_| SnapshotError::Allocation)?;
        self.pending.push((child, next_depth));
        Ok(())
    }
}

fn validate_child_shape(child: MapRef<'_>, depth: usize) -> Result<(), SnapshotError> {
    if depth >= 8 || child.count().map_err(|error| checkpoint_error(&error))? == 0 {
        return Err(SnapshotError::InvalidCursor);
    }
    Ok(())
}

fn validate_unplanned_request_map(map: MapRef<'_>) -> Result<usize, SnapshotError> {
    UnplannedWalk::new(map)?.run()
}

struct SweepWalk<'a, 'b> {
    plans: &'b RequestTokenPlans,
    pending: Vec<(MapRef<'a>, usize, [Option<FieldId>; 8])>,
    leaves: usize,
}

impl<'a, 'b> SweepWalk<'a, 'b> {
    fn new(map: MapRef<'a>, plans: &'b RequestTokenPlans) -> Result<Self, SnapshotError> {
        let mut pending = crate::try_vec_exact(8, SnapshotError::Allocation)?;
        validate_child_shape(map, 0)?;
        pending.push((map, 0, [None; 8]));
        Ok(Self {
            plans,
            pending,
            leaves: 0,
        })
    }

    fn run(mut self) -> Result<usize, SnapshotError> {
        while let Some((map, depth, mut path)) = self.pending.pop() {
            self.visit(map, depth, &mut path)?;
        }
        Ok(self.leaves)
    }

    fn visit(
        &mut self,
        map: MapRef<'a>,
        depth: usize,
        path: &mut [Option<FieldId>; 8],
    ) -> Result<(), SnapshotError> {
        for entry in map.try_iter().map_err(|error| checkpoint_error(&error))? {
            let (key, value) = entry.map_err(|error| checkpoint_error(&error))?;
            self.entry(key, value, depth, path)?;
        }
        Ok(())
    }

    fn entry(
        &mut self,
        key: KeyRef<'a>,
        value: ValueRef<'a>,
        depth: usize,
        path: &mut [Option<FieldId>; 8],
    ) -> Result<(), SnapshotError> {
        let next_depth = prefix(key, depth, path)?;
        let token = self.token_for(path, next_depth)?;
        if token.path_len == next_depth {
            if !token_value_matches(&value, token.value_type) {
                return Err(SnapshotError::InvalidCursor);
            }
            self.leaves = self
                .leaves
                .checked_add(1)
                .ok_or(SnapshotError::InvalidCursor)?;
            return Ok(());
        }
        let ValueRef::Map(child) = value else {
            return Err(SnapshotError::InvalidCursor);
        };
        validate_child_shape(child, next_depth)?;
        self.pending
            .try_reserve(1)
            .map_err(|_| SnapshotError::Allocation)?;
        self.pending.push((child, next_depth, *path));
        Ok(())
    }

    fn token_for(
        &self,
        path: &[Option<FieldId>; 8],
        next_depth: usize,
    ) -> Result<&RequestTokenPlan, SnapshotError> {
        let prefix = path.get(..next_depth).ok_or(SnapshotError::InvalidCursor)?;
        self.plans
            .entries
            .iter()
            .flatten()
            .find(|token| token.path.starts_with(prefix))
            .ok_or(SnapshotError::InvalidCursor)
    }
}

fn prefix(
    key: KeyRef<'_>,
    depth: usize,
    path: &mut [Option<FieldId>; 8],
) -> Result<usize, SnapshotError> {
    let KeyRef::Field(field) = key else {
        return Err(SnapshotError::InvalidCursor);
    };
    let prefix = path.get_mut(..=depth).ok_or(SnapshotError::InvalidCursor)?;
    *prefix.last_mut().ok_or(SnapshotError::InvalidCursor)? = Some(field);
    Ok(prefix.len())
}

fn validate_sweep_request_map(
    map: MapRef<'_>,
    plans: &RequestTokenPlans,
) -> Result<usize, SnapshotError> {
    SweepWalk::new(map, plans)?.run()
}

fn token_value_matches(value: &ValueRef<'_>, token_type: TokenType) -> bool {
    match (token_type, value) {
        (TokenType::String, ValueRef::Text(text_value)) => !text_value.is_empty(),
        (TokenType::Integer, ValueRef::Int(_)) | (TokenType::Boolean, ValueRef::Bool(_)) => true,
        _ => false,
    }
}

fn sweep_request_value<'a>(
    request: MapRef<'a>,
    token: &RequestTokenPlan,
) -> Result<Option<ValueRef<'a>>, SnapshotError> {
    let path = token
        .path
        .get(..token.path_len)
        .ok_or(SnapshotError::InvalidPagePlan)?;
    let Some((leaf, parents)) = path.split_last() else {
        return Err(SnapshotError::InvalidPagePlan);
    };
    let Some(present_leaf) = *leaf else {
        return Err(SnapshotError::InvalidPagePlan);
    };
    let mut map = request;
    for field in parents {
        let Some(present_field) = field else {
            return Err(SnapshotError::InvalidPagePlan);
        };
        match map
            .get_field(*present_field)
            .map_err(|error| checkpoint_error(&error))?
        {
            Some(ValueRef::Map(child)) => map = child,
            Some(_) => return Err(SnapshotError::InvalidCursor),
            None => return Ok(None),
        }
    }
    let value = map
        .get_field(present_leaf)
        .map_err(|error| checkpoint_error(&error))?;
    if value.is_some_and(|item_value| !token_value_matches(&item_value, token.value_type)) {
        return Err(SnapshotError::InvalidCursor);
    }
    Ok(value)
}

fn sweep_checkpoint_request(checkpoint: &[u8]) -> Option<(u32, &[u8])> {
    let mut decoder = Decoder::new(checkpoint);
    if checkpoint.len() > MAX_CONTINUATION_BYTES
        || decoder.map().ok()? != Some(3)
        || decoder.u32().ok()? != SWEEP_PAGES
    {
        return None;
    }
    let pages = decoder.u32().ok()?;
    if pages == 0 || decoder.u32().ok()? != SWEEP_CURRENT {
        return None;
    }
    let request = decoder.bytes().ok()?;
    (decoder.u32().ok()? == SWEEP_PARTIAL
        && !decoder.bool().ok()?
        && decoder.position() == checkpoint.len())
    .then_some((pages, request))
}

fn checkpoint_error(error: &RecordError) -> SnapshotError {
    match error {
        RecordError::Allocation => SnapshotError::Allocation,
        RecordError::NotMap
        | RecordError::DepthLimit
        | RecordError::SizeLimit
        | RecordError::NotOneItem { .. }
        | RecordError::Missing { .. }
        | RecordError::Malformed { .. }
        | RecordError::UnsignedOutOfRange { .. }
        | RecordError::SignedOutOfRange { .. }
        | RecordError::FloatType { .. }
        | RecordError::KeyType { .. }
        | RecordError::KeyOutOfOrder { .. }
        | RecordError::DuplicateKey { .. }
        | RecordError::ValueType { .. }
        | RecordError::FieldIdZero { .. }
        | RecordError::NanosOutOfRange { .. }
        | RecordError::NotUtf8 { .. }
        | RecordError::Tag { .. }
        | RecordError::IndefiniteLength { .. }
        | RecordError::TimeShape { .. }
        | RecordError::NegativeNanos { .. }
        | RecordError::Encode
        | RecordError::ExclusionPath { .. }
        | RecordError::ExclusionKey { .. }
        | RecordError::ExclusionCount { .. }
        | RecordError::DuplicateExclusion
        | RecordError::KindMismatch { .. } => SnapshotError::InvalidCursor,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::catalog::runtime::{
        ItemPlan, TokenBinding, TokenPlacement, TokenSelection,
    };
    use inventory_core::inventory::{AccountId, Kind, OperationId, Region, ResourceId, ServiceId};
    use inventory_core::record::{Key, Value};
    use std::collections::BTreeMap;
    use std::error::Error;

    fn checkpoint(request: Value) -> Result<(Vec<u8>, [u8; 32]), Box<dyn Error>> {
        let resolved_request = Record::encode(&request)?;
        let digest = *resolved_request
            .content_hash(&Exclusions::none())?
            .as_bytes();
        let checkpoint = Record::encode(&Value::Map(BTreeMap::from([
            (Key::Field(FieldId::new(SWEEP_PAGES)?), Value::Int(1)),
            (
                Key::Field(FieldId::new(SWEEP_CURRENT)?),
                Value::Bytes(resolved_request.into_bytes()),
            ),
            (Key::Field(FieldId::new(SWEEP_PARTIAL)?), Value::Bool(false)),
        ])))?;
        Ok((checkpoint.into_bytes(), digest))
    }

    fn token_request(token: Value) -> Result<Value, RecordError> {
        Ok(Value::Map(BTreeMap::from([(
            Key::Field(FieldId::new(1)?),
            token,
        )])))
    }

    fn page_plan_with_tokens(tokens: Vec<TokenBinding>) -> PagePlan {
        PagePlan {
            items: ItemPlan::Root,
            tokens: tokens.into_boxed_slice(),
            page_size: None,
            max_page_size: None,
            truncated_path: None,
        }
    }

    fn page_plan(path: &[u32], value_type: TokenType) -> Result<PagePlan, RecordError> {
        let request_path = path
            .iter()
            .map(|field| FieldId::new(*field))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(PagePlan {
            items: ItemPlan::Root,
            tokens: vec![TokenBinding {
                request_path: request_path.into_boxed_slice(),
                response_path: vec![FieldId::new(1)?].into_boxed_slice(),
                value_type,
                request_placement: TokenPlacement::Query("token".to_owned()),
                response_placement: TokenPlacement::Body(vec![FieldId::new(1)?].into_boxed_slice()),
                optional: false,
                selection: TokenSelection::Value,
            }]
            .into_boxed_slice(),
            page_size: None,
            max_page_size: None,
            truncated_path: None,
        })
    }

    #[test]
    fn unplanned_sweep_checkpoint_accepts_supported_paths_and_values() -> Result<(), Box<dyn Error>>
    {
        let (valid, digest) = checkpoint(token_request(Value::Text("next".to_owned()))?)?;
        verify_sweep_checkpoint(&valid, digest, None)?;

        let (integer_token, resolved_digest) = checkpoint(token_request(Value::Int(1))?)?;
        verify_sweep_checkpoint(&integer_token, resolved_digest, None)?;

        let typed_values = Value::Map(BTreeMap::from([
            (Key::Field(FieldId::new(7)?), Value::Int(0)),
            (Key::Field(FieldId::new(9)?), Value::Bool(false)),
        ]));
        let (resolved_typed_values, typed_values_digest) = checkpoint(typed_values)?;
        verify_sweep_checkpoint(&resolved_typed_values, typed_values_digest, None)?;

        let extra_fields = Value::Map(BTreeMap::from([
            (Key::Field(FieldId::new(1)?), Value::Text("next".to_owned())),
            (Key::Field(FieldId::new(2)?), Value::Int(4)),
        ]));
        let (resolved_extra_fields, checkpoint_digest) = checkpoint(extra_fields)?;
        verify_sweep_checkpoint(&resolved_extra_fields, checkpoint_digest, None)?;

        for invalid in [
            token_request(Value::Text(String::new()))?,
            Value::Map(BTreeMap::new()),
            Value::Map(BTreeMap::from([(
                Key::Field(FieldId::new(2)?),
                Value::Text(String::new()),
            )])),
            Value::Map(BTreeMap::from([(
                Key::Field(FieldId::new(1)?),
                Value::Bytes(vec![1]),
            )])),
            token_request(Value::Null)?,
        ] {
            let (checkpoint, sweep_digest) = checkpoint(invalid)?;
            assert_eq!(
                verify_sweep_checkpoint(&checkpoint, sweep_digest, None),
                Err(SnapshotError::InvalidCursor)
            );
        }
        let (owned_valid, _) = checkpoint(token_request(Value::Text("next".to_owned()))?)?;
        assert_eq!(
            verify_sweep_checkpoint(&owned_valid, [0; 32], None),
            Err(SnapshotError::InvalidCursor)
        );

        let nested_empty = Value::Map(BTreeMap::from([(
            Key::Field(FieldId::new(9)?),
            Value::Map(BTreeMap::from([(
                Key::Field(FieldId::new(10)?),
                Value::Text(String::new()),
            )])),
        )]));
        let (resolved_nested_empty, verified_digest) = checkpoint(nested_empty)?;
        assert_eq!(
            verify_sweep_checkpoint(&resolved_nested_empty, verified_digest, None),
            Err(SnapshotError::InvalidCursor)
        );
        Ok(())
    }

    #[test]
    fn invalid_optional_only_page_plan_is_rejected() -> Result<(), Box<dyn Error>> {
        let invalid_optional_only = page_plan_with_tokens(vec![TokenBinding {
            request_path: vec![FieldId::new(1)?].into_boxed_slice(),
            response_path: vec![FieldId::new(1)?].into_boxed_slice(),
            value_type: TokenType::String,
            request_placement: TokenPlacement::Query("token".to_owned()),
            response_placement: TokenPlacement::Body(vec![FieldId::new(1)?].into_boxed_slice()),
            optional: true,
            selection: TokenSelection::Value,
        }]);
        assert!(matches!(
            request_token_plan(&invalid_optional_only),
            Err(SnapshotError::InvalidPagePlan)
        ));
        Ok(())
    }

    #[test]
    fn empty_token_page_plan_rejects_cursor_shape() -> Result<(), Box<dyn Error>> {
        let plan = page_plan_with_tokens(Vec::new());
        let tokens = request_token_plan(&plan)?;
        assert_eq!(tokens.len, 0);
        let (checkpoint, digest) = checkpoint(token_request(Value::Text("legacy".to_owned()))?)?;
        assert_eq!(
            verify_sweep_checkpoint(&checkpoint, digest, Some(&tokens)),
            Err(SnapshotError::InvalidCursor)
        );
        Ok(())
    }

    #[test]
    fn page_plan_paths_and_token_types_are_enforced() -> Result<(), Box<dyn Error>> {
        let integer_plan = page_plan(&[7, 3], TokenType::Integer)?;
        let integer_tokens = request_token_plan(&integer_plan)?;
        let integer_request = Value::Map(BTreeMap::from([(
            Key::Field(FieldId::new(7)?),
            Value::Map(BTreeMap::from([(
                Key::Field(FieldId::new(3)?),
                Value::Int(0),
            )])),
        )]));
        let (integer_checkpoint, integer_digest) = checkpoint(integer_request)?;
        verify_sweep_checkpoint(&integer_checkpoint, integer_digest, Some(&integer_tokens))?;

        let boolean_plan = page_plan(&[9], TokenType::Boolean)?;
        let boolean_tokens = request_token_plan(&boolean_plan)?;
        let boolean_request = Value::Map(BTreeMap::from([(
            Key::Field(FieldId::new(9)?),
            Value::Bool(false),
        )]));
        let (boolean_checkpoint, boolean_digest) = checkpoint(boolean_request)?;
        verify_sweep_checkpoint(&boolean_checkpoint, boolean_digest, Some(&boolean_tokens))?;

        for (request, plan) in [
            (
                Value::Map(BTreeMap::from([(
                    Key::Field(FieldId::new(7)?),
                    Value::Map(BTreeMap::from([(
                        Key::Field(FieldId::new(3)?),
                        Value::Text("integer-mismatch".to_owned()),
                    )])),
                )])),
                &integer_tokens,
            ),
            (
                Value::Map(BTreeMap::from([(
                    Key::Field(FieldId::new(8)?),
                    Value::Int(1),
                )])),
                &integer_tokens,
            ),
            (
                Value::Map(BTreeMap::from([
                    (
                        Key::Field(FieldId::new(7)?),
                        Value::Map(BTreeMap::from([(
                            Key::Field(FieldId::new(3)?),
                            Value::Int(1),
                        )])),
                    ),
                    (Key::Field(FieldId::new(8)?), Value::Int(2)),
                ])),
                &integer_tokens,
            ),
            (Value::Map(BTreeMap::new()), &integer_tokens),
        ] {
            let (invalid, digest) = checkpoint(request)?;
            assert_eq!(
                verify_sweep_checkpoint(&invalid, digest, Some(plan)),
                Err(SnapshotError::InvalidCursor)
            );
        }
        Ok(())
    }

    #[test]
    fn page_plan_checkpoint_validation_is_atomic_at_the_session_boundary()
    -> Result<(), Box<dyn Error>> {
        let first_source = source(76)?;
        let checkpoint_child = child("page-plan-checkpoint")?;
        let integer_plan = page_plan(&[7, 3], TokenType::Integer)?;
        let first = checkpoint(Value::Map(BTreeMap::from([(
            Key::Field(FieldId::new(7)?),
            Value::Map(BTreeMap::from([(
                Key::Field(FieldId::new(3)?),
                Value::Int(0),
            )])),
        )])))?;
        let invalid = checkpoint(Value::Map(BTreeMap::from([(
            Key::Field(FieldId::new(7)?),
            Value::Map(BTreeMap::from([(
                Key::Field(FieldId::new(3)?),
                Value::Text("wrong type".to_owned()),
            )])),
        )])))?;
        let mut session = SnapshotSession::new_with_page_plan(
            first_source.clone(),
            std::slice::from_ref(&checkpoint_child),
            &integer_plan,
        )?;
        assert_eq!(
            session.accept_page(SourcePage {
                source: &first_source,
                cursor: None,
                continuation_digest: None,
                next_cursor: Some(&first.0),
                next_continuation_digest: Some(first.1),
                children: &[],
                evidence_verified: true,
                done: false,
            })?,
            PageProgress::Advanced { accepted_pages: 1 }
        );
        let update = [ChildUpdate {
            source: &first_source,
            child: &checkpoint_child,
            evidence: ChildEvidence::Verified,
        }];
        assert_eq!(
            session.accept_page(SourcePage {
                source: &first_source,
                cursor: Some(&first.0),
                continuation_digest: Some(first.1),
                next_cursor: Some(&invalid.0),
                next_continuation_digest: Some(invalid.1),
                children: &update,
                evidence_verified: true,
                done: false,
            }),
            Err(SnapshotError::InvalidCursor)
        );
        assert_eq!(session.accepted_pages(), 1);
        assert_eq!(session.status(), SessionStatus::Incomplete);
        assert_eq!(
            session.child_readiness(&checkpoint_child),
            Some(ChildReadiness::Pending)
        );
        assert!(session.take_publication()?.is_none());

        let second_source = source(77)?;
        let boolean_plan = page_plan(&[9], TokenType::Boolean)?;
        let boolean = checkpoint(Value::Map(BTreeMap::from([(
            Key::Field(FieldId::new(9)?),
            Value::Bool(false),
        )])))?;
        let mut next_session =
            SnapshotSession::new_with_page_plan(second_source.clone(), &[], &boolean_plan)?;
        assert_eq!(
            next_session.accept_page(SourcePage {
                source: &second_source,
                cursor: None,
                continuation_digest: None,
                next_cursor: Some(&boolean.0),
                next_continuation_digest: Some(boolean.1),
                children: &[],
                evidence_verified: true,
                done: false,
            })?,
            PageProgress::Advanced { accepted_pages: 1 }
        );
        assert_eq!(
            next_session.accept_page(SourcePage {
                source: &second_source,
                cursor: Some(&boolean.0),
                continuation_digest: Some(boolean.1),
                next_cursor: None,
                next_continuation_digest: None,
                children: &[],
                evidence_verified: true,
                done: true,
            })?,
            PageProgress::Complete { accepted_pages: 2 }
        );
        assert!(matches!(
            next_session.take_publication()?,
            Some(publication) if publication.children().is_empty()
        ));

        let string_source = source(78)?;
        let string_child = child("page-plan-string-loop")?;
        let string_plan = page_plan(&[2, 7], TokenType::String)?;
        let string = checkpoint(Value::Map(BTreeMap::from([(
            Key::Field(FieldId::new(2)?),
            Value::Map(BTreeMap::from([(
                Key::Field(FieldId::new(7)?),
                Value::Text("next".to_owned()),
            )])),
        )])))?;
        let mut rebuilt_session = SnapshotSession::new_with_page_plan(
            string_source.clone(),
            std::slice::from_ref(&string_child),
            &string_plan,
        )?;
        assert_eq!(
            rebuilt_session.accept_page(SourcePage {
                source: &string_source,
                cursor: None,
                continuation_digest: None,
                next_cursor: Some(&string.0),
                next_continuation_digest: Some(string.1),
                children: &[],
                evidence_verified: true,
                done: false,
            })?,
            PageProgress::Advanced { accepted_pages: 1 }
        );
        let string_update = [ChildUpdate {
            source: &string_source,
            child: &string_child,
            evidence: ChildEvidence::Verified,
        }];
        assert_eq!(
            rebuilt_session.accept_page(SourcePage {
                source: &string_source,
                cursor: Some(&string.0),
                continuation_digest: Some(string.1),
                next_cursor: Some(&string.0),
                next_continuation_digest: Some(string.1),
                children: &string_update,
                evidence_verified: true,
                done: false,
            }),
            Err(SnapshotError::CursorLoop)
        );
        assert_eq!(rebuilt_session.accepted_pages(), 1);
        assert_eq!(rebuilt_session.status(), SessionStatus::Incomplete);
        assert_eq!(
            rebuilt_session.child_readiness(&string_child),
            Some(ChildReadiness::Pending)
        );
        assert!(rebuilt_session.take_publication()?.is_none());
        Ok(())
    }

    fn source(value: i64) -> Result<SourceObservationKey, Box<dyn Error>> {
        let resource = ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::parse("us-east-1")?,
            kind: Kind::parse("AWS::S3::Bucket")?,
            id: ResourceId::parse("batch-source")?,
        };
        let record = Record::encode(&Value::Map(BTreeMap::from([(
            Key::Field(FieldId::new(1)?),
            Value::Int(value),
        )])))?;
        let observation = Observation::new(resource, record, &Exclusions::none(), None)?;
        Ok(SourceObservationKey::from_observation(&observation))
    }

    fn child(branch: &str) -> Result<ScopeKey, Box<dyn Error>> {
        let parent = ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::parse("us-east-1")?,
            kind: Kind::parse("AWS::S3::Bucket")?,
            id: ResourceId::parse("batch-parent")?,
        };
        Ok(ScopeKey::new(
            parent.account.clone(),
            parent.region.clone(),
            ServiceId::parse("s3")?,
            OperationId::parse("ListObjectsV2")?,
            Some(parent),
        )?
        .with_branch(branch.to_owned())?)
    }

    #[test]
    fn invalid_checkpoint_after_a_valid_page_cannot_publish() -> Result<(), Box<dyn Error>> {
        let first_source = source(1)?;
        let checkpoint_child = child("invalid-checkpoint")?;
        let (first_cursor, first_digest) =
            checkpoint(token_request(Value::Text("first".to_owned()))?)?;
        let (invalid_cursor, invalid_digest) =
            checkpoint(token_request(Value::Text(String::new()))?)?;
        let mut session = SnapshotSession::new(
            first_source.clone(),
            ExpectedChildPlan::Complete(std::slice::from_ref(&checkpoint_child)),
        )?;
        assert_eq!(
            session.accept_page(SourcePage {
                source: &first_source,
                cursor: None,
                continuation_digest: None,
                next_cursor: Some(&first_cursor),
                next_continuation_digest: Some(first_digest),
                children: &[],
                evidence_verified: true,
                done: false,
            })?,
            PageProgress::Advanced { accepted_pages: 1 }
        );
        let updates = [ChildUpdate {
            source: &first_source,
            child: &checkpoint_child,
            evidence: ChildEvidence::Verified,
        }];
        assert_eq!(
            session.accept_page(SourcePage {
                source: &first_source,
                cursor: Some(&first_cursor),
                continuation_digest: Some(first_digest),
                next_cursor: Some(&invalid_cursor),
                next_continuation_digest: Some(invalid_digest),
                children: &updates,
                evidence_verified: true,
                done: false,
            }),
            Err(SnapshotError::InvalidCursor)
        );
        assert_eq!(session.accepted_pages(), 1);
        assert_eq!(session.status(), SessionStatus::Incomplete);
        assert_eq!(
            session.child_readiness(&checkpoint_child),
            Some(ChildReadiness::Pending)
        );
        assert!(session.take_publication()?.is_none());
        assert_eq!(
            session.accept_page(SourcePage {
                source: &first_source,
                cursor: Some(&first_cursor),
                continuation_digest: Some(first_digest),
                next_cursor: None,
                next_continuation_digest: None,
                children: &updates,
                evidence_verified: true,
                done: true,
            }),
            Err(SnapshotError::Blocked)
        );
        assert!(session.take_publication()?.is_none());
        Ok(())
    }

    #[test]
    fn invalid_child_batch_does_not_apply_a_prior_valid_update() -> Result<(), Box<dyn Error>> {
        let first_source = source(1)?;
        let other_source = source(2)?;
        let first_child = child("first")?;
        let second_child = child("second")?;
        let mut session = SnapshotSession::new(
            first_source.clone(),
            ExpectedChildPlan::Complete(&[first_child.clone(), second_child.clone()]),
        )?;
        let updates = [
            ChildUpdate {
                source: &first_source,
                child: &first_child,
                evidence: ChildEvidence::Verified,
            },
            ChildUpdate {
                source: &other_source,
                child: &second_child,
                evidence: ChildEvidence::Verified,
            },
        ];
        assert_eq!(
            session.update_children(&first_source, &updates),
            Err(SnapshotError::ChildMismatch)
        );
        assert_eq!(
            session.child_readiness(&first_child),
            Some(ChildReadiness::Pending)
        );
        assert_eq!(
            session.child_readiness(&second_child),
            Some(ChildReadiness::Pending)
        );
        assert_eq!(session.status(), SessionStatus::Incomplete);
        assert!(session.take_publication()?.is_none());
        Ok(())
    }
}
