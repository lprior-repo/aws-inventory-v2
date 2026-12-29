mod bytes;
#[cfg(test)]
mod tests;
mod work;

pub use work::{ScopeFinish, WorkBatchFailure, WorkCommit, WorkCommitResult};

use super::{PageCommit, StoreError, WorkSpec};
use inventory_core::inventory::page_charge::{LeaseCharge, PageCharge};

/// Maximum independently leased pages in one atomic PostgreSQL commit.
pub const MAX_COMMIT_BATCH_PAGES: usize = 256;
/// Logical variable-length payload bound; excludes Rust allocator overhead.
pub const MAX_COMMIT_BATCH_BYTES: usize = 67_108_864;

/// One independently leased page and its optional continuation-lease interval.
///
/// `PgStore::commit_batch` returns owned inputs with semantic rejections so the
/// caller can isolate valid pages without cloning payloads. An ambiguous
/// acknowledgement still follows the existing work-lease recovery protocol.
pub struct BatchCommit {
    pub page: PageCommit,
    pub keep_ms: Option<i64>,
}

impl BatchCommit {
    pub fn payload_bytes(&self) -> Result<usize, StoreError> {
        bytes::page(&self.page, &[])
    }

    pub fn payload_bytes_with_expected_children(
        &self,
        expected_children: &[inventory_core::inventory::ScopeKey],
    ) -> Result<usize, StoreError> {
        bytes::page(&self.page, expected_children)
    }
}

impl PageCommit {
    pub fn page_charge(&self) -> PageCharge<'_, WorkSpec> {
        PageCharge {
            lease: LeaseCharge {
                sweep: self.lease.sweep().as_str(),
                scope: self.lease.scope(),
                bindings: self.lease.bindings(),
                context: self.lease.context(),
                generation: self.lease.generation(),
                token: self.lease.token(),
            },
            observations: &self.observations,
            edges: &self.edges,
            unresolved: &self.unresolved,
            tags: &self.tags,
            children: &self.children,
            next_token: self.next_token.as_deref(),
            continuation_digest: self.continuation_digest,
            done: self.done,
            observed_at_ms: self.observed_at_ms,
        }
    }
}

/// Pure admission accounting shared by bounded producers and the store.
///
/// The byte count covers variable-length input data, not Rust structure or
/// allocator overhead. A rejected addition leaves this accumulator unchanged.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BatchCounts {
    rows: [usize; 6],
    pages: usize,
    items: usize,
    payload: usize,
}

impl BatchCounts {
    pub fn try_add(&mut self, item: &BatchCommit) -> Result<(), StoreError> {
        self.add_page(item, &[])
    }

    pub fn try_add_page_with_expected_children(
        &mut self,
        item: &BatchCommit,
        expected_children: &[inventory_core::inventory::ScopeKey],
    ) -> Result<(), StoreError> {
        validate_expected_children(&item.page, expected_children)?;
        self.add_page(item, expected_children)
    }

    fn add_page(
        &mut self,
        item: &BatchCommit,
        expected_children: &[inventory_core::inventory::ScopeKey],
    ) -> Result<(), StoreError> {
        let page = &item.page;
        if let Some(keep) = item.keep_ms {
            super::work::keep_interval(keep)?;
        }
        let tags = page
            .tags
            .iter()
            .try_fold(0_usize, |count, tags| add(count, tags.tags().len()))?;
        let additions = [
            page.observations.len(),
            page.edges.len(),
            page.unresolved.len(),
            page.tags.len(),
            tags,
            page.children.len(),
        ];
        self.add_counts(
            additions,
            item.payload_bytes_with_expected_children(expected_children)?,
            true,
        )
    }

    pub fn partition_work(batch: &[WorkCommit]) -> Result<Vec<&[WorkCommit]>, StoreError> {
        let mut partitions = Vec::new();
        let mut remaining = batch;
        let mut counts = Self::default();
        for item in batch {
            let mut single = Self::default();
            single.try_add_work(item)?;
            if counts.try_merge(&single).is_err() {
                let (prefix, rest) = remaining
                    .split_at_checked(counts.items())
                    .ok_or(StoreError::Invalid("commit batch size overflow"))?;
                partitions.push(prefix);
                remaining = rest;
                counts = single;
            }
        }
        if !remaining.is_empty() {
            partitions.push(remaining);
        }
        Ok(partitions)
    }

    /// Accounts for either work kind. The same item and byte limits apply to
    /// empty terminal outcomes, including their UTF-8 detail and lease payload.
    pub fn try_add_work(&mut self, item: &WorkCommit) -> Result<(), StoreError> {
        match item {
            WorkCommit::Page(item) => self.try_add(item),
            WorkCommit::PageWithExpectedChildren {
                item,
                expected_children,
            } => self.try_add_page_with_expected_children(item, expected_children),
            WorkCommit::Finish(item) => {
                item.validate()?;
                self.add_counts([0; 6], item.payload_bytes()?, false)
            }
        }
    }

    /// Merges another counts accumulator into this one, validating all bounds.
    ///
    /// Individual items must have been validated and accounted for before being
    /// merged. This operation checks only the cumulative batch limits; it does
    /// not re-walk item payloads or re-validate item invariants. A rejected
    /// merge leaves this accumulator unchanged.
    pub fn try_merge(&mut self, other: &BatchCounts) -> Result<(), StoreError> {
        let mut next = *self;
        for (count, addition) in next.rows.iter_mut().zip(other.rows) {
            *count = add(*count, addition)?;
        }
        next.pages = add(next.pages, other.pages)?;
        next.items = add(next.items, other.items)?;
        next.payload = add(next.payload, other.payload)?;
        if next
            .rows
            .iter()
            .zip([100_000, 10_000, 10_000, 50_000, 50_000, 10_000])
            .any(|(count, bound)| *count > bound)
            || next.payload > MAX_COMMIT_BATCH_BYTES
            || next.items > MAX_COMMIT_BATCH_PAGES
        {
            return Err(StoreError::Invalid(
                "commit batch payload or row counts exceed bounds",
            ));
        }
        *self = next;
        Ok(())
    }

    fn add_counts(
        &mut self,
        rows: [usize; 6],
        payload: usize,
        page: bool,
    ) -> Result<(), StoreError> {
        self.try_merge(&Self {
            rows,
            pages: usize::from(page),
            items: 1,
            payload,
        })
    }

    pub fn pages(&self) -> usize {
        self.pages
    }

    /// Total independently leased inputs, including non-page finishes.
    pub fn items(&self) -> usize {
        self.items
    }

    pub fn payload_bytes(&self) -> usize {
        self.payload
    }
}

pub(in crate::inventory) fn validate_expected_children(
    page: &PageCommit,
    expected_children: &[inventory_core::inventory::ScopeKey],
) -> Result<(), StoreError> {
    if expected_children.len() > 10_000 || page.children.len() > 10_000 {
        return Err(StoreError::Invalid(
            "expected child scope count exceeds bound",
        ));
    }
    if expected_children.iter().any(|scope| {
        scope.account() != page.lease.scope().account()
            // A child discovered from a row that emits no resource has no parent;
            // only a present parent identity can be inconsistent with its scope.
            || scope.parent().is_some_and(|parent| {
                parent.account != *scope.account() || parent.region != *scope.region()
            })
    }) {
        return Err(StoreError::Invalid(
            "expected child scope has invalid parent identity",
        ));
    }
    let expected: std::collections::BTreeSet<_> = expected_children.iter().collect();
    let emitted: std::collections::BTreeSet<_> =
        page.children.iter().map(|child| child.scope()).collect();
    if expected.len() != expected_children.len()
        || emitted.len() != page.children.len()
        || expected != emitted
    {
        return Err(StoreError::Invalid(
            "expected child scopes differ from admitted child scopes",
        ));
    }
    Ok(())
}

pub(in crate::inventory) fn validate(batch: &[BatchCommit]) -> Result<(), StoreError> {
    let mut counts = BatchCounts::default();
    for item in batch {
        counts.try_add(item)?;
    }
    Ok(())
}

pub(in crate::inventory) fn validate_work(batch: &[WorkCommit]) -> Result<(), StoreError> {
    let mut counts = BatchCounts::default();
    for item in batch {
        counts.try_add_work(item)?;
    }
    Ok(())
}

fn add(left: usize, right: usize) -> Result<usize, StoreError> {
    left.checked_add(right)
        .ok_or(StoreError::Invalid("commit batch size overflow"))
}

/// Owns rejected page inputs so callers can isolate them without cloning payloads.
pub struct BatchFailure {
    items: Vec<BatchCommit>,
    error: StoreError,
}

impl BatchFailure {
    pub(crate) fn new(items: Vec<BatchCommit>, error: StoreError) -> Self {
        Self { items, error }
    }

    pub fn into_parts(self) -> (Vec<BatchCommit>, StoreError) {
        (self.items, self.error)
    }
}

#[cfg(test)]
mod page_charge_tests {
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use bytes::Bytes;
    use inventory_core::inventory::{
        AccountId, Kind, MAX_DISCOVERY_CONTEXT_BYTES, Observation, OperationId, Region, ResourceId,
        ResourceKey, ScopeKey, ServiceId,
    };
    use inventory_core::record::{Exclusions, Record, Value};

    use super::{BatchCommit, BatchCounts, PageCommit, StoreError, WorkSpec};
    use crate::inventory::{SweepId, WorkLease, work::LeasePayload};

    fn page_with_members(
        children: usize,
        context: Bytes,
    ) -> Result<BatchCommit, Box<dyn std::error::Error>> {
        let account = AccountId::parse("123456789012")?;
        let region = Region::Global;
        let scope = |operation| {
            ScopeKey::new(
                account.clone(),
                region.clone(),
                ServiceId::parse("example")?,
                OperationId::parse(operation)?,
                None,
            )
        };
        let sweep = SweepId::new("sweep".into())?;
        let root = scope("ListRoot")?;
        let mut child = WorkSpec::new(sweep.clone(), scope("ListChild")?, None, b"bb".to_vec())?
            .with_shared_context(context)?;
        child.mark_scope_member(ResourceId::parse("member")?);
        let key = ResourceKey {
            account,
            region,
            kind: Kind::parse("AWS::Example::Thing")?,
            id: ResourceId::parse("r")?,
        };
        let record = Record::encode(&Value::Map(BTreeMap::new()))?;
        let observation = Observation::new(key, record, &Exclusions::none(), None)?;
        Ok(BatchCommit {
            page: PageCommit {
                lease: WorkLease {
                    sweep,
                    payload: LeasePayload::shared(root, b"bb".to_vec(), Vec::new()),
                    generation: 1,
                    token: Some(Arc::from(b"old".as_slice())),
                    lease_until_ms: 10,
                    pending_work: None,
                    coordinator: None,
                },
                observations: vec![observation],
                edges: Vec::new(),
                unresolved: Vec::new(),
                tags: Vec::new(),
                children: vec![child; children],
                next_token: Some(b"next".to_vec()),
                continuation_digest: Some([1; 32]),
                done: false,
                observed_at_ms: 1,
            },
            keep_ms: None,
        })
    }

    #[test]
    fn page_payload_counts_evidence_and_membership_without_scope_encoding()
    -> Result<(), Box<dyn std::error::Error>> {
        let item = page_with_members(1, Bytes::new())?;
        assert_eq!(item.payload_bytes()?, 133);
        let mut counts = BatchCounts::default();
        counts.try_add(&item)?;
        assert_eq!(counts.payload_bytes(), 133);
        Ok(())
    }

    #[test]
    fn page_payload_is_uncapped_and_charges_shared_context_per_child()
    -> Result<(), Box<dyn std::error::Error>> {
        let context = Bytes::from(vec![0; MAX_DISCOVERY_CONTEXT_BYTES]);
        let item = page_with_members(64, context)?;
        assert_eq!(item.payload_bytes()?, 67_111_958);
        let mut counts = BatchCounts::default();
        assert!(matches!(
            counts.try_add(&item),
            Err(StoreError::Invalid(
                "commit batch payload or row counts exceed bounds"
            ))
        ));
        assert_eq!(counts, BatchCounts::default());
        Ok(())
    }
}
