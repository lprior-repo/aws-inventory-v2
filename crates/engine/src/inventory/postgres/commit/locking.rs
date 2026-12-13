mod discovery;
mod group;

use super::{batching::Prepared, lifecycle, resources::State};
use crate::inventory::StoreError;
use crate::inventory::postgres::lease;
use group::Group;
use inventory_core::inventory::ResourceKey;
use sqlx::{Postgres, Transaction};
use std::collections::{BTreeMap, BTreeSet};

const MAX_GROUPS: usize = 64;
pub(super) const MAX_ATTEMPTS: u8 = 4;

#[derive(Clone, Copy, Eq, PartialEq)]
enum Mode {
    Shared,
    Exclusive,
}

pub(super) struct Plan {
    base: BTreeSet<Group>,
    held: BTreeSet<Group>,
    mode: Mode,
}

pub(super) struct Held<'a> {
    pub drains: Vec<lifecycle::Drain<'a>>,
    pub deferred: Option<lifecycle::Deferred<'a>>,
}

/// The sole constructor takes both existing transaction-level fences in order.
#[cfg(feature = "memory-shadow")]
pub(super) struct ShadowFences<'t, 'c> {
    tx: &'t mut Transaction<'c, Postgres>,
}

#[cfg(feature = "memory-shadow")]
impl<'t, 'c> ShadowFences<'t, 'c> {
    pub(super) async fn acquire(tx: &'t mut Transaction<'c, Postgres>) -> Result<Self, StoreError> {
        lease::references(tx, true).await?;
        lease::lock(tx).await?;
        Ok(Self { tx })
    }

    pub(super) fn tx(&mut self) -> &mut Transaction<'c, Postgres> {
        self.tx
    }
}

impl Plan {
    pub(super) fn new(prepared: &Prepared<'_>) -> Self {
        let base: BTreeSet<_> = prepared
            .inputs
            .iter()
            .filter_map(|input| input.item.page())
            .flat_map(|page| {
                page.observations
                    .iter()
                    .map(|row| row.key())
                    .chain(page.tags.iter().map(|tags| tags.resource()))
            })
            .chain(
                prepared
                    .inputs
                    .iter()
                    .filter_map(|input| input.tag_finish.map(|(key, _)| key)),
            )
            .map(Group::resource)
            .collect();
        let mut held = base.clone();
        // Child admission changes lifecycle state and must take the exclusive
        // reference fence before any writes. Two shared child-producing
        // commits can otherwise each hold a different lifecycle tuple and
        // deadlock while inserting their children in opposite order.
        let child_producing = prepared.inputs.iter().any(|input| {
            input
                .item
                .page()
                .is_some_and(|page| !page.children.is_empty())
        });
        let mut mode = if child_producing || held.len() > MAX_GROUPS {
            Mode::Exclusive
        } else {
            Mode::Shared
        };
        if mode == Mode::Shared {
            'references: for reference in prepared.inputs.iter().flat_map(|input| {
                input
                    .item
                    .page()
                    .into_iter()
                    .flat_map(|page| &page.unresolved)
                    .chain(input.direct.iter().map(|(reference, _)| reference))
            }) {
                for group in Group::target(&reference.target) {
                    held.insert(group);
                    if held.len() > MAX_GROUPS {
                        mode = Mode::Exclusive;
                        break 'references;
                    }
                }
            }
        }
        Self { base, held, mode }
    }

    pub(super) fn fallback(&mut self) {
        if self.mode == Mode::Shared {
            self.mode = Mode::Exclusive;
        }
    }

    /// None means the caller must roll back before retrying. Never upgrade the
    /// shared reference gate, or acquire additional group locks out of order.
    pub(super) async fn acquire<'a>(
        &mut self,
        tx: &mut Transaction<'_, Postgres>,
        prepared: &'a Prepared<'_>,
    ) -> Result<Option<Held<'a>>, StoreError> {
        self.gate(tx).await?;
        let fenced = self.mode == Mode::Exclusive;
        let lifecycle = lifecycle::acquire(tx, prepared, fenced).await?;
        self.acquire_groups(tx, prepared, lifecycle).await
    }

    #[cfg(feature = "memory-shadow")]
    pub(super) async fn acquire_shadow<'a>(
        &mut self,
        fences: &mut ShadowFences<'_, '_>,
        prepared: &'a Prepared<'_>,
    ) -> Result<Option<Held<'a>>, StoreError> {
        self.fallback();
        let lifecycle = lifecycle::acquire_shadow(fences, prepared).await?;
        self.acquire_groups(fences.tx(), prepared, lifecycle).await
    }

    async fn acquire_groups<'a>(
        &mut self,
        tx: &mut Transaction<'_, Postgres>,
        prepared: &'a Prepared<'_>,
        lifecycle: lifecycle::Lifecycle<'a>,
    ) -> Result<Option<Held<'a>>, StoreError> {
        let (drains, deferred) = match lifecycle {
            lifecycle::Lifecycle::Decided(drains) => (drains, None),
            lifecycle::Lifecycle::Deferred(deferred) => (Vec::new(), Some(deferred)),
            lifecycle::Lifecycle::Contended => {
                self.fallback();
                return Ok(None);
            }
        };
        // Admission takes the lifecycle gate before coordinator rows. Match
        // that order and never wait on a coordinator while holding work rows.
        prepared.validate_coordinators(tx).await?;
        if self.mode == Mode::Shared {
            if !self.concurrent(tx).await? {
                return Ok(None);
            }
        } else {
            let mut groups = self.base.clone();
            for drain in &drains {
                groups.extend(group::account(tx, drain.account).await?);
            }
            group::lock(tx, &groups).await?;
        }
        // A same-lease advance changes the exact lease deadline. If terminal
        // discovery raced another successful commit, this check rejects it.
        prepared.validate_leases(tx).await?;
        Ok(Some(Held { drains, deferred }))
    }

    async fn gate(&self, tx: &mut Transaction<'_, Postgres>) -> Result<(), StoreError> {
        match self.mode {
            Mode::Shared => {
                sqlx::query("SELECT pg_advisory_xact_lock_shared(14,2)")
                    .execute(&mut **tx)
                    .await?;
            }
            Mode::Exclusive => lease::references(tx, true).await?,
        }
        Ok(())
    }

    async fn concurrent(&mut self, tx: &mut Transaction<'_, Postgres>) -> Result<bool, StoreError> {
        if self.base.is_empty() && self.held.is_empty() {
            return Ok(true);
        }
        let request = discovery::Request::new(&self.base)?;
        if self.held != self.base || !discovery::lock_isolated(tx, &request).await? {
            let Some(required) = discovery::required(tx, &request).await? else {
                self.fallback();
                return Ok(false);
            };
            self.held.extend(required);
            if self.held.len() > MAX_GROUPS {
                self.fallback();
                return Ok(false);
            }
            group::lock(tx, &self.held).await?;
        }
        // READ COMMITTED supplies a fresh snapshot here, after every lock wait.
        // This reread is required even when the original set was empty.
        let Some(required) = discovery::required(tx, &request).await? else {
            self.fallback();
            return Ok(false);
        };
        let complete = required.is_subset(&self.held);
        self.held.extend(required);
        Ok(complete)
    }

    /// Retained lower-priority facets can activate references absent from both
    /// the incoming page and the previous active candidate index.
    pub(super) fn covers(&mut self, states: &BTreeMap<&ResourceKey, State<'_>>) -> bool {
        if self.mode != Mode::Shared {
            return true;
        }
        let mut complete = true;
        for state in states.values().filter_map(|state| state.prepared.as_ref()) {
            for (reference, _, _) in &state.aggregate.references {
                for group in Group::target(&reference.target) {
                    if self.held.insert(group) {
                        complete = false;
                    }
                    if self.held.len() > MAX_GROUPS {
                        self.fallback();
                        return false;
                    }
                }
            }
        }
        complete
    }
}
