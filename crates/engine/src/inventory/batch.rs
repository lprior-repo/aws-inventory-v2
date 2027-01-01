mod bytes;
#[cfg(test)]
mod tests;
mod work;

pub use work::{ScopeFinish, WorkBatchFailure, WorkCommit, WorkCommitResult};

use super::{PageCommit, StoreError, WorkSpec};
use inventory_core::inventory::page_charge::{LeaseCharge, PageCharge};

pub const MAX_COMMIT_BATCH_PAGES: usize = 256;
pub const MAX_COMMIT_BATCH_BYTES: usize = 67_108_864;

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
    #[must_use]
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

    pub fn try_add_work(&mut self, item: &WorkCommit) -> Result<(), StoreError> {
        match item {
            WorkCommit::Page(page_item) => self.try_add(page_item),
            WorkCommit::PageWithExpectedChildren {
                item: inner_item,
                expected_children,
            } => self.try_add_page_with_expected_children(inner_item, expected_children),
            WorkCommit::Finish(finish_item) => {
                finish_item.validate()?;
                self.add_counts([0; 6], finish_item.payload_bytes()?, false)
            }
        }
    }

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

    #[must_use]
    pub const fn pages(&self) -> usize {
        self.pages
    }

    #[must_use]
    pub const fn items(&self) -> usize {
        self.items
    }

    #[must_use]
    pub const fn payload_bytes(&self) -> usize {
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
        page.children.iter().map(WorkSpec::scope).collect();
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

pub struct BatchFailure {
    items: Vec<BatchCommit>,
    error: StoreError,
}

impl BatchFailure {
    pub(crate) const fn new(items: Vec<BatchCommit>, error: StoreError) -> Self {
        Self { items, error }
    }

    #[must_use]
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

#[cfg(test)]
mod invariant_tests;
