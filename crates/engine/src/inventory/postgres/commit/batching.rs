mod input;
mod leases;

pub(super) use input::Item;

use super::validation;
use crate::inventory::postgres::fleet;
use crate::inventory::{
    BatchCommit, ChangeStats, CommitResult, FleetLease, PageCommit, SchemaRegistry, StoreError,
    WorkCommit, WorkCommitResult, WorkLease,
};
use inventory_core::inventory::{
    AccountId, ResourceId, ResourceKey, TagCoverage, UnresolvedReference,
};
use sqlx::{Postgres, Transaction};
use std::collections::BTreeMap;

pub(super) struct Input<'a> {
    pub item: Item<'a>,
    pub expected_children: Option<Vec<Vec<u8>>>,
    pub child_scope_evidence: bool,
    pub scope: Vec<u8>,
    pub direct: Vec<(UnresolvedReference, ResourceId)>,
    pub tag_finish: Option<(&'a ResourceKey, TagCoverage)>,
}

impl Input<'_> {
    /// Only ordinary durable mixed runs may group these queue-only transitions.
    pub fn can_group_terminal(&self) -> bool {
        match self.item {
            Item::Page(item, expected_children) => {
                let page = &item.page;
                !self.child_scope_evidence
                    && expected_children.is_none()
                    && is_empty_terminal_page(page)
                    && self.direct.is_empty()
                    && page.continuation_digest.is_none()
                    && page.next_token.is_none()
            }
            Item::Finish(_) => self.tag_finish.is_none(),
        }
    }

    /// Grouped pages may advance only their own already-locked cursor.
    /// Overflow stays on the serial path, where a repeated cursor may still
    /// settle successfully without retaining a lease.
    pub fn can_group_page_writes(&self, copy_min_rows: usize) -> bool {
        match self.item {
            Item::Page(item, expected_children) => {
                let page = &item.page;
                !self.child_scope_evidence
                    && expected_children.is_none()
                    && page.edges.is_empty()
                    && page.unresolved.is_empty()
                    && page.tags.is_empty()
                    && page.children.is_empty()
                    && self.expected_children.is_none()
                    && (page.done
                        || item
                            .keep_ms
                            .is_none_or(|ms| crate::inventory::work::kept_until(page, ms).is_ok()))
                    && self.direct.is_empty()
                    && page.observations.len() < copy_min_rows
            }
            Item::Finish(_) => false,
        }
    }
}

pub(super) struct Prepared<'a> {
    pub inputs: Vec<Input<'a>>,
    order: Vec<usize>,
    coordinators: BTreeMap<&'a AccountId, &'a FleetLease>,
}

impl<'a> Prepared<'a> {
    pub fn new(registry: &SchemaRegistry, batch: &'a [BatchCommit]) -> Result<Self, StoreError> {
        Self::prepare(registry, batch.iter().map(|item| Item::Page(item, None)))
    }

    pub fn single_with_expected_children(
        registry: &SchemaRegistry,
        item: &'a BatchCommit,
        expected: Option<&'a [inventory_core::inventory::ScopeKey]>,
    ) -> Result<Self, StoreError> {
        Self::prepare(registry, std::iter::once(Item::Page(item, expected)))
    }

    pub fn work(registry: &SchemaRegistry, batch: &'a [WorkCommit]) -> Result<Self, StoreError> {
        Self::prepare(
            registry,
            batch.iter().map(|item| match item {
                WorkCommit::Page(item) => Item::Page(item, None),
                WorkCommit::PageWithExpectedChildren {
                    item,
                    expected_children,
                } => Item::Page(item, Some(expected_children)),
                WorkCommit::Finish(item) => Item::Finish(item),
            }),
        )
    }

    pub fn prepare(
        registry: &SchemaRegistry,
        items: impl Iterator<Item = Item<'a>>,
    ) -> Result<Self, StoreError> {
        let inputs = items
            .map(|item| item.prepare(registry))
            .collect::<Result<Vec<_>, _>>()?;
        let mut identities = BTreeMap::new();
        let mut accounts = BTreeMap::new();
        let mut coordinators = BTreeMap::new();
        for (index, input) in inputs.iter().enumerate() {
            let lease = input.item.lease();
            if let Some(coordinator) = lease.coordinator.as_deref() {
                register(&mut coordinators, lease.scope().account(), coordinator)?;
            }
            if identities
                .insert((lease.sweep().as_str(), input.scope.as_slice()), index)
                .is_some()
            {
                return Err(StoreError::Invalid("commit batch repeats a leased scope"));
            }
            if accounts
                .insert(lease.sweep().as_str(), lease.scope().account())
                .is_some_and(|account| account != lease.scope().account())
            {
                return Err(StoreError::Invalid(
                    "commit batch mixes accounts within a sweep",
                ));
            }
        }
        let order = identities.into_values().collect();
        Ok(Self {
            inputs,
            order,
            coordinators,
        })
    }

    /// Fleet rows are locked in account order, held through COMMIT.
    pub async fn validate_coordinators(
        &self,
        tx: &mut Transaction<'_, Postgres>,
    ) -> Result<(), StoreError> {
        for coordinator in self.coordinators.values() {
            fleet::validate_shared(tx, coordinator).await?;
        }
        Ok(())
    }

    /// Match resume's canonical work-row order before any page data is changed.
    pub async fn validate_leases(
        &self,
        tx: &mut Transaction<'_, Postgres>,
    ) -> Result<(), StoreError> {
        if self.inputs.len() > 1 {
            return leases::validate(tx, self).await;
        }
        for index in &self.order {
            let input = self.inputs.get(*index).ok_or(StoreError::Invalid(
                "commit lease order exceeds input bounds",
            ))?;
            match input.item {
                Item::Page(item, _) => validation::lease(tx, &item.page).await?,
                Item::Finish(item) => {
                    crate::inventory::postgres::lease::validate(
                        tx,
                        &item.lease,
                        item.observed_at_ms,
                    )
                    .await?
                }
            }
        }
        Ok(())
    }

    pub fn empty_terminal(&self) -> bool {
        self.inputs.len() > 1 && self.inputs.iter().all(Input::can_group_terminal)
    }
}

pub(super) fn is_empty_terminal_page(page: &PageCommit) -> bool {
    page.done
        && page.observations.is_empty()
        && page.edges.is_empty()
        && page.unresolved.is_empty()
        && page.tags.is_empty()
        && page.children.is_empty()
}

fn register<'a>(
    coordinators: &mut BTreeMap<&'a AccountId, &'a FleetLease>,
    account: &'a AccountId,
    coordinator: &'a FleetLease,
) -> Result<(), StoreError> {
    if coordinator.account() != account
        || coordinators
            .insert(account, coordinator)
            .is_some_and(|old| {
                old.epoch() != coordinator.epoch()
                    || old.owner() != coordinator.owner()
                    || old.contract_hash() != coordinator.contract_hash()
            })
    {
        return Err(StoreError::FleetLeaseLost);
    }
    Ok(())
}

pub(super) struct Outcome {
    pub stats: ChangeStats,
    pub repeated_token: bool,
    pub keep_until: Option<i64>,
}

pub(super) trait Collect {
    type Output;
    fn collect(outcomes: Vec<Outcome>) -> Result<Self::Output, StoreError>;
}

pub(super) struct Single;

impl Collect for Single {
    type Output = Outcome;

    fn collect(mut outcomes: Vec<Outcome>) -> Result<Self::Output, StoreError> {
        if outcomes.len() != 1 {
            return Err(StoreError::Invalid(
                "single-page commit produced a different result count",
            ));
        }
        outcomes
            .pop()
            .ok_or(StoreError::Invalid("single-page result is absent"))
    }
}

pub(super) struct Many;

impl Collect for Many {
    type Output = Vec<Outcome>;

    fn collect(outcomes: Vec<Outcome>) -> Result<Self::Output, StoreError> {
        Ok(outcomes)
    }
}

impl Outcome {
    fn result(&self, page: &PageCommit) -> CommitResult {
        CommitResult {
            stats: self.stats,
            next_generation: (!page.done && !self.repeated_token)
                .then_some(page.lease.generation()),
            repeated_token: self.repeated_token,
        }
    }

    pub fn owned(self, page: PageCommit) -> (CommitResult, Option<WorkLease>) {
        let result = self.result(&page);
        let kept = self
            .keep_until
            .map(|until| page.lease.continued(page.next_token, until));
        (result, kept)
    }

    pub fn work(self, item: WorkCommit) -> WorkCommitResult {
        match item {
            WorkCommit::Page(item) | WorkCommit::PageWithExpectedChildren { item, .. } => {
                let (result, kept) = self.owned(item.page);
                WorkCommitResult::Page {
                    result,
                    kept: kept.map(Box::new),
                }
            }
            WorkCommit::Finish(_) => WorkCommitResult::Finish(self.stats),
        }
    }
}
