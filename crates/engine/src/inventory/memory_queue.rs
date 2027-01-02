//! Fresh, single-account work queue. The owner serializes access and stages
//! page effects separately. Limits bound logical payload, not allocator RSS.
use super::work::{keep_interval, kept_until_from, transitions::encode_scope};
use super::{MAX_TOKEN_BYTES, PageCommit, StoreError, SweepId, SweepSummary, WorkLease, WorkSpec};
use inventory_core::inventory::sweep_cursor::SweepCursorMarker;
use inventory_core::inventory::{AccountId, ScopeOutcome};
use md5::{Digest, Md5};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

type Key = Arc<[u8]>;
type Priority = (std::cmp::Reverse<bool>, [u8; 16]);
type OrderKey = (Priority, Key);

pub(super) fn guard_cursor_progress(cursor_bytes: Option<&[u8]>) -> Result<(), StoreError> {
    match SweepCursorMarker::read(cursor_bytes) {
        SweepCursorMarker::Opaque | SweepCursorMarker::Complete => Ok(()),
        SweepCursorMarker::Partial | SweepCursorMarker::Malformed => Err(StoreError::StaleLease),
    }
}

fn scope_priority(scope: &[u8]) -> [u8; 16] {
    Md5::digest(scope).into()
}

pub(super) struct Queue {
    sweep: SweepId,
    account: AccountId,
    max_work: usize,
    max_tokens: usize,
    max_bytes: usize,
    bytes: usize,
    tokens: usize,
    entries: BTreeMap<Key, Entry>,
    ready: BTreeSet<OrderKey>,
    leased: BTreeMap<Key, i64>,
    expired: BTreeSet<OrderKey>,
    by_expiry: BTreeSet<(i64, Key)>,
    high_water_now: i64,
}

struct Entry {
    work: WorkSpec,
    priority: Priority,
    generation: i64,
    committed_generation: i64,
    retained_until: Option<i64>,
    history: BTreeSet<[u8; 32]>,
    outcome: Option<ScopeOutcome>,
}

pub(super) struct LeaseFence {
    pub(super) offset: usize,
    pub(super) generation: i64,
    pub(super) change: LeaseChange,
}

pub(super) enum LeaseChange {
    Reclaim { previous: i64, retained: bool },
    Renew { previous_until: i64, until: i64 },
}

fn lease_change(
    generation: i64,
    previous: i64,
    retained_until: Option<i64>,
    until: i64,
) -> Option<LeaseChange> {
    let retained = retained_until.is_some();
    if generation > previous.saturating_add(i64::from(!retained)) {
        Some(LeaseChange::Reclaim { previous, retained })
    } else {
        retained_until
            .filter(|&prior| prior < until)
            .map(|previous_until| LeaseChange::Renew {
                previous_until,
                until,
            })
    }
}

fn expired_at(deadline: i64, now: i64) -> bool {
    deadline <= now
}

impl Queue {
    pub(super) fn new(
        sweep: SweepId,
        account: AccountId,
        max_work: usize,
        max_tokens: usize,
        max_bytes: usize,
    ) -> Result<Self, StoreError> {
        if max_work == 0 || max_tokens == 0 || max_bytes == 0 {
            return Err(StoreError::Invalid("memory queue limits must be positive"));
        }
        Ok(Self {
            sweep,
            account,
            max_work,
            max_tokens,
            max_bytes,
            bytes: 0,
            tokens: 0,
            entries: BTreeMap::new(),
            ready: BTreeSet::new(),
            leased: BTreeMap::new(),
            expired: BTreeSet::new(),
            by_expiry: BTreeSet::new(),
            high_water_now: 0,
        })
    }

    pub(super) fn seed(&mut self, works: &[WorkSpec]) -> Result<(), StoreError> {
        let (items, bytes) = self.prepared_seeds(works, self.bytes)?;
        self.insert_seeds(items);
        self.bytes = bytes;
        Ok(())
    }

    fn prepared_seeds(
        &self,
        works: &[WorkSpec],
        mut bytes: usize,
    ) -> Result<(BTreeMap<Key, Entry>, usize), StoreError> {
        let completed = !self.entries.is_empty() && self.ready.is_empty() && self.leased.is_empty();
        let mut staged = BTreeMap::new();
        for work in works {
            self.check_sweep(work.sweep())?;
            if work.scope().account() != &self.account {
                return Err(StoreError::Invalid(
                    "memory queue work belongs to another account",
                ));
            }
            work.validate_context()?;
            let encoded = encode_scope(work.scope())?;
            if self.entries.contains_key(encoded.as_slice())
                || staged.contains_key(encoded.as_slice())
            {
                continue;
            }
            if completed {
                return Err(StoreError::Invalid("completed sweep cannot admit new work"));
            }
            if self.entries.len().saturating_add(staged.len()) >= self.max_work {
                return Err(StoreError::Invalid("memory queue work limit exceeded"));
            }
            bytes = [
                encoded.len(),
                work.bindings.len(),
                work.context.len(),
                token_bytes(&work.token),
            ]
            .into_iter()
            .try_fold(bytes, |total, count| self.add_bytes(total, count))?;
            let priority = (
                std::cmp::Reverse(work.early_start()),
                scope_priority(&encoded),
            );
            staged.insert(
                Key::from(encoded),
                Entry {
                    work: work.clone(),
                    priority,
                    generation: 0,
                    committed_generation: 0,
                    retained_until: None,
                    history: BTreeSet::new(),
                    outcome: None,
                },
            );
        }
        Ok((staged, bytes))
    }

    fn insert_seeds(&mut self, items: BTreeMap<Key, Entry>) {
        for (key, entry) in items {
            if !entry.work.is_region_unavailable() {
                self.ready.insert((entry.priority, Arc::clone(&key)));
            }
            self.entries.insert(key, entry);
        }
    }

    // The durable queue prioritizes (last_complete, early_start DESC, md5(scope_key)::uuid,
    // scope_key). Within each priority, expired and ready work compete by
    // the same stable digest order. Claims return in that deterministic order.
    fn claim_candidates(
        &mut self,
        now: i64,
        limit: usize,
    ) -> Result<BTreeSet<OrderKey>, StoreError> {
        let clock_regressed = now < self.high_water_now;
        self.high_water_now = self.high_water_now.max(now);
        for _ in 0..self.by_expiry.len() {
            if !self
                .by_expiry
                .first()
                .is_some_and(|(deadline, _)| expired_at(*deadline, now))
            {
                break;
            }
            let (_, key) = self
                .by_expiry
                .pop_first()
                .ok_or(StoreError::Invalid("memory expiry index drift"))?;
            let entry = self
                .entries
                .get(&key)
                .ok_or(StoreError::Invalid("memory queue index drift"))?;
            self.expired.insert((entry.priority, key));
        }
        let mut chosen: BTreeSet<_> = self.ready.iter().take(limit).cloned().collect();
        let expired: Vec<_> = if clock_regressed {
            self.expired
                .iter()
                .filter(|(_, key)| {
                    self.leased
                        .get(key)
                        .is_some_and(|deadline| expired_at(*deadline, now))
                })
                .take(limit)
                .cloned()
                .collect()
        } else {
            self.expired.iter().take(limit).cloned().collect()
        };
        for order_key in &expired {
            chosen.insert(order_key.clone());
            if chosen.len() > limit {
                chosen.pop_last();
            }
        }
        Ok(chosen)
    }

    pub(super) fn claim(
        &mut self,
        sweep: &SweepId,
        now: i64,
        lease_ms: i64,
        limit: u16,
        with_depth: bool,
    ) -> Result<Vec<WorkLease>, StoreError> {
        self.check_sweep(sweep)?;
        if limit == 0 || (with_depth && limit != 1) {
            return Err(StoreError::Invalid("invalid memory claim batch limit"));
        }
        if now < 0 {
            return Err(StoreError::Invalid("invalid lease interval"));
        }
        let until = now
            .checked_add(keep_interval(lease_ms)?)
            .ok_or(StoreError::Invalid("lease interval overflow"))?;
        let converted_limit = usize::from(limit);
        let chosen = self.claim_candidates(now, converted_limit)?;
        let depth = if with_depth {
            Some(self.pending()?)
        } else {
            None
        };
        let mut lease_plan = Vec::with_capacity(chosen.len());
        for (_, key) in chosen {
            let entry = self
                .entries
                .get(&key)
                .ok_or(StoreError::Invalid("memory queue index drift"))?;
            let generation = entry
                .generation
                .checked_add(1)
                .ok_or(StoreError::LeaseGenerationOverflow)?;
            lease_plan.push((
                key,
                WorkLease {
                    sweep: self.sweep.clone(),
                    payload: super::work::LeasePayload::from_shared_context(
                        entry.work.scope().clone(),
                        entry.work.bindings.clone(),
                        entry.work.context.clone(),
                    ),
                    generation,
                    token: entry.work.token.as_deref().map(Arc::from),
                    lease_until_ms: until,
                    pending_work: depth,
                    coordinator: None,
                },
            ));
        }
        for (key, lease) in &lease_plan {
            let priority = self
                .entries
                .get(key)
                .ok_or(StoreError::Invalid("memory queue index drift"))?
                .priority;
            let entry = self
                .entries
                .get_mut(key)
                .ok_or(StoreError::Invalid("memory queue index drift"))?;
            entry.generation = lease.generation;
            self.ready.remove(&(priority, Arc::clone(key)));
            self.expired.remove(&(priority, Arc::clone(key)));
            self.set_lease(key, until);
        }
        Ok(lease_plan.into_iter().map(|(_, lease)| lease).collect())
    }

    pub(super) fn advance(
        &mut self,
        page: &PageCommit,
        lease_ms: Option<i64>,
    ) -> Result<(bool, Option<WorkLease>), StoreError> {
        if page.done != page.continuation_digest.is_none()
            || page.done != page.next_token.is_none()
            || token_bytes(&page.next_token) > MAX_TOKEN_BYTES
        {
            return Err(StoreError::Invalid(
                "page continuation token and digest are inconsistent or out of bounds",
            ));
        }
        let (key, entry) = self.live(&page.lease, Some(page.observed_at_ms))?;
        let current_until = self
            .leased
            .get(&key)
            .copied()
            .ok_or(StoreError::StaleLease)?;
        let resolved_lease_ms = lease_ms.map(keep_interval).transpose()?;
        let digest = page.continuation_digest;
        let repeated = digest.is_some_and(|inner_digest| entry.history.contains(&inner_digest));
        let new_digest = digest.filter(|_| !repeated);
        let terminal = page.done || repeated;
        let until = resolved_lease_ms
            .filter(|_| !terminal)
            .map(|duration| kept_until_from(page, duration, current_until))
            .transpose()?;
        let next = if terminal {
            None
        } else {
            page.next_token.clone()
        };
        let tokens = self
            .tokens
            .saturating_add(usize::from(new_digest.is_some()));
        if tokens > self.max_tokens {
            return Err(StoreError::Invalid(
                "memory queue token history limit exceeded",
            ));
        }
        let bytes = self
            .bytes
            .checked_sub(token_bytes(&entry.work.token))
            .ok_or(StoreError::Invalid("memory queue byte accounting drift"))?;
        let resolved_bytes = self.add_bytes(bytes, token_bytes(&next))?;
        let resolved_bytes_2 = self.add_bytes(
            resolved_bytes,
            new_digest.map_or(0, |resolved_digest| resolved_digest.len()),
        )?;
        let (children, entry_bytes) = self.prepared_seeds(&page.children, resolved_bytes_2)?;
        let resolved_entry = self.entries.get_mut(&key).ok_or(StoreError::StaleLease)?;
        if let Some(present_digest) = new_digest {
            resolved_entry.history.insert(present_digest);
        }
        resolved_entry.committed_generation = resolved_entry.generation;
        resolved_entry.retained_until = until;
        resolved_entry.work.token = next.clone();
        let kept = if terminal {
            resolved_entry.outcome = Some(if repeated {
                ScopeOutcome::Partial
            } else {
                ScopeOutcome::Complete
            });
            self.clear_lease(&key);
            None
        } else if let Some(present_until) = until {
            self.set_lease(&key, present_until);
            Some(page.lease.clone().continued(next, present_until))
        } else {
            self.clear_lease(&key);
            let priority = self
                .entries
                .get(&key)
                .map_or_else(Priority::default, |item_entry| item_entry.priority);
            self.ready.insert((priority, key));
            None
        };
        self.insert_seeds(children);
        self.bytes = entry_bytes;
        self.tokens = tokens;
        Ok((repeated, kept))
    }

    pub(super) fn finish(
        &mut self,
        lease: &WorkLease,
        at: i64,
        outcome: ScopeOutcome,
        detail: Option<&str>,
    ) -> Result<(), StoreError> {
        super::validation::validate_detail(detail)?;
        let (key, _) = self.live(lease, Some(at))?;
        let entry = self.entries.get_mut(&key).ok_or(StoreError::StaleLease)?;
        if outcome != ScopeOutcome::Unobserved
            || detail != Some(WorkSpec::REGION_UNAVAILABLE_DETAIL)
        {
            entry.outcome = Some(outcome);
        }
        self.clear_lease(&key);
        Ok(())
    }

    pub(super) fn release(&mut self, lease: &WorkLease) -> Result<(), StoreError> {
        let generation = lease
            .generation
            .checked_add(1)
            .ok_or(StoreError::LeaseGenerationOverflow)?;
        let (key, _) = self.live(lease, None)?;
        let priority = self
            .entries
            .get(&key)
            .ok_or(StoreError::StaleLease)?
            .priority;
        self.entries
            .get_mut(&key)
            .ok_or(StoreError::StaleLease)?
            .generation = generation;
        self.clear_lease(&key);
        self.ready.insert((priority, key));
        Ok(())
    }

    pub(super) fn renew(
        &mut self,
        lease: &WorkLease,
        now: i64,
        lease_ms: i64,
    ) -> Result<(), StoreError> {
        if now < 0 {
            return Err(StoreError::Invalid("invalid lease interval"));
        }
        let interval = keep_interval(lease_ms)?;
        let (key, _) = self.live(lease, Some(now))?;
        let current = self
            .leased
            .get(&key)
            .copied()
            .ok_or(StoreError::StaleLease)?;
        let renewed = now
            .checked_add(interval)
            .ok_or(StoreError::Invalid("lease interval overflow"))?;
        self.set_lease(&key, current.max(renewed));
        Ok(())
    }

    pub(super) fn current_lease(
        &self,
        lease: &WorkLease,
        observed_at: i64,
        offset: usize,
    ) -> Result<(WorkLease, Option<LeaseFence>), StoreError> {
        let (key, entry) = self.live(lease, Some(observed_at))?;
        let until = self
            .leased
            .get(&key)
            .copied()
            .ok_or(StoreError::StaleLease)?;
        let change = lease_change(
            entry.generation,
            entry.committed_generation,
            entry.retained_until,
            until,
        );
        let fence = change.map(|inner_change| LeaseFence {
            offset,
            generation: entry.generation,
            change: inner_change,
        });
        let mut current = lease.clone();
        current.lease_until_ms = until;
        Ok((current, fence))
    }

    pub(super) fn summary(&self, sweep: &SweepId) -> Result<SweepSummary, StoreError> {
        self.check_sweep(sweep)?;
        let mut summary = SweepSummary {
            work_pending: self.pending()?,
            ..SweepSummary::default()
        };
        // The staging owner fills resources_observed using deduplicated effects.
        for outcome in self.entries.values().filter_map(|entry| entry.outcome) {
            let count = match outcome {
                ScopeOutcome::Complete => &mut summary.complete_scopes,
                ScopeOutcome::Partial => &mut summary.partial_scopes,
                ScopeOutcome::Inaccessible => &mut summary.inaccessible_scopes,
                ScopeOutcome::Unsupported => &mut summary.unsupported_scopes,
                ScopeOutcome::Failed => &mut summary.failed_scopes,
                ScopeOutcome::Unobserved => &mut summary.unobserved_scopes,
            };
            *count = count
                .checked_add(1)
                .ok_or(StoreError::Invalid("memory queue scope count overflow"))?;
        }
        Ok(summary)
    }

    fn live(&self, lease: &WorkLease, at: Option<i64>) -> Result<(Key, &Entry), StoreError> {
        self.check_sweep(lease.sweep())?;
        if at.is_some_and(|item_at| item_at < 0) {
            return Err(StoreError::Invalid("negative observation timestamp"));
        }
        let encoded = encode_scope(lease.scope())?;
        let (key, entry) = self
            .entries
            .get_key_value(encoded.as_slice())
            .ok_or(StoreError::StaleLease)?;
        let current_until = self.leased.get(key).copied();
        if current_until.is_none()
            || entry.generation != lease.generation
            || entry.work.token.as_deref() != lease.token()
            || entry.work.bindings != lease.bindings()
            || entry.work.context != lease.context()
            || at.is_some_and(|item_at| {
                current_until.is_some_and(|until| expired_at(until, item_at))
            })
        {
            return Err(StoreError::StaleLease);
        }
        Ok((Arc::clone(key), entry))
    }

    // Keep one deadline entry for each fence. Replacing a keep/reclaim
    // cannot leave historical entries in the expiry index.
    fn set_lease(&mut self, key: &Key, deadline: i64) {
        let priority = self
            .entries
            .get(key)
            .map_or_else(Priority::default, |entry| entry.priority);
        self.expired.remove(&(priority, Arc::clone(key)));
        if let Some(old) = self.leased.insert(Arc::clone(key), deadline) {
            self.by_expiry.remove(&(old, Arc::clone(key)));
        }
        self.by_expiry.insert((deadline, Arc::clone(key)));
    }

    fn clear_lease(&mut self, key: &Key) {
        let priority = self
            .entries
            .get(key)
            .map_or_else(Priority::default, |entry| entry.priority);
        self.expired.remove(&(priority, Arc::clone(key)));
        if let Some(deadline) = self.leased.remove(key) {
            self.by_expiry.remove(&(deadline, Arc::clone(key)));
        }
    }

    fn check_sweep(&self, sweep: &SweepId) -> Result<(), StoreError> {
        if sweep != &self.sweep {
            return Err(StoreError::ActiveSweepConflict);
        }
        Ok(())
    }

    fn pending(&self) -> Result<u64, StoreError> {
        self.ready
            .len()
            .checked_add(self.leased.len())
            .and_then(|sum| u64::try_from(sum).ok())
            .ok_or(StoreError::Invalid("memory queue depth overflow"))
    }

    fn add_bytes(&self, total: usize, more: usize) -> Result<usize, StoreError> {
        total
            .checked_add(more)
            .filter(|size| *size <= self.max_bytes)
            .ok_or(StoreError::Invalid("memory queue byte limit exceeded"))
    }
}

fn token_bytes(token: &Option<Vec<u8>>) -> usize {
    token.as_ref().map_or(0, Vec::len)
}

#[cfg(test)]
mod tests;
