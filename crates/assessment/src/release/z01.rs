use std::collections::{BTreeMap, BTreeSet};

use inventory_core::inventory::{
    AccountId, Kind, Region, ResourceKey, ScopeKey, ScopeOutcome, ServiceId,
};

mod decision;
#[cfg(kani)]
mod proofs;

pub use decision::{CollectionMode, KindDelta, Presence};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reproduction {
    pub seed: u64,
    pub mode: CollectionMode,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Resource {
    pub fields: BTreeMap<String, String>,
    pub tags: BTreeMap<String, String>,
    pub relations: BTreeSet<ResourceKey>,
    pub actionable: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Capture {
    pub reproduction: Reproduction,
    pub scopes: BTreeMap<ScopeKey, ScopeOutcome>,
    pub kinds: BTreeMap<Kind, Presence>,
    pub services: BTreeMap<Kind, ServiceId>,
    pub resources: BTreeMap<ResourceKey, Resource>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScopeTransition {
    pub base: Option<ScopeOutcome>,
    pub head: Option<ScopeOutcome>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Delta {
    pub reproduction: Reproduction,
    pub kinds: BTreeMap<Kind, KindDelta>,
    pub scope_changes: BTreeMap<ScopeKey, ScopeTransition>,
    pub added: BTreeSet<ResourceKey>,
    pub removed: BTreeSet<ResourceKey>,
    pub unproven: BTreeSet<ResourceKey>,
    pub fields_changed: u32,
    pub tags_changed: u32,
    pub relations_changed: u32,
    pub actionability_changed: u32,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ReleaseError {
    #[error("collection modes differ between the captures")]
    UnequalModes,
    #[error("reproduction seeds differ between the captures")]
    UnequalSeeds,
    #[error("resource is under kind {0}, which the capture does not declare")]
    UndeclaredKind(Kind),
    #[error("resource count does not match the declared presence of kind {0}")]
    CountMismatch(Kind),
    #[error("resource count for kind {0} is not representable")]
    CountOverflow(Kind),
    #[error("delta counter overflowed")]
    CounterOverflow,
}

#[derive(Default)]
struct Coverage {
    groups: BTreeMap<AccountId, BTreeMap<Region, BTreeMap<ServiceId, bool>>>,
    services: BTreeMap<ServiceId, bool>,
}

pub fn delta(base: &Capture, head: &Capture) -> Result<Delta, ReleaseError> {
    if !decision::reproduction_modes_match(base.reproduction.mode, head.reproduction.mode) {
        return Err(ReleaseError::UnequalModes);
    }
    if base.reproduction.seed != head.reproduction.seed {
        return Err(ReleaseError::UnequalSeeds);
    }
    validate(base)?;
    validate(head)?;

    let comparison = Comparison {
        base,
        head,
        cover: coverage(base, head),
    };

    let mut added = BTreeSet::new();
    let mut removed = BTreeSet::new();
    let mut unproven = BTreeSet::new();
    let mut counters = Counters::default();

    for (key, base_resource) in &base.resources {
        match head.resources.get(key) {
            Some(head_resource) if comparison.identity_comparable(key) => {
                counters.add(base_resource, head_resource)?;
            }
            None if comparison.identity_comparable(key) => {
                removed.insert(key.clone());
            }
            _ => {
                unproven.insert(key.clone());
            }
        }
    }
    for key in head.resources.keys() {
        if base.resources.contains_key(key) {
            continue;
        }
        if comparison.identity_comparable(key) {
            added.insert(key.clone());
        } else {
            unproven.insert(key.clone());
        }
    }

    let kinds = kind_deltas(&comparison, &unproven)?;

    Ok(Delta {
        reproduction: base.reproduction,
        kinds,
        scope_changes: scope_changes(base, head),
        added,
        removed,
        unproven,
        fields_changed: counters.fields,
        tags_changed: counters.tags,
        relations_changed: counters.relations,
        actionability_changed: counters.actionability,
    })
}

struct Comparison<'a> {
    base: &'a Capture,
    head: &'a Capture,
    cover: Coverage,
}

impl Comparison<'_> {
    fn mapped_service(&self, kind: &Kind) -> Option<&ServiceId> {
        match (self.base.services.get(kind), self.head.services.get(kind)) {
            (Some(base), Some(head)) if base == head => Some(base),
            _ => None,
        }
    }

    fn identity_comparable(&self, key: &ResourceKey) -> bool {
        let service = self.mapped_service(&key.kind);
        let groups_proven = service.is_some_and(|item_service| {
            covered(&self.cover, &key.account, &key.region, item_service)
        });
        decision::comparable(
            service.is_some(),
            groups_proven,
            known(self.base.kinds.get(&key.kind)),
            known(self.head.kinds.get(&key.kind)),
        )
    }

    fn kind_proven(&self, kind: &Kind, unproven_kinds: &BTreeSet<&Kind>) -> bool {
        let service = self.mapped_service(kind);
        let services_proven = service
            .and_then(|item_service| self.cover.services.get(item_service))
            .copied()
            .unwrap_or(false);
        decision::kind_proven(
            service.is_some(),
            services_proven,
            unproven_kinds.contains(kind),
        )
    }
}

#[derive(Default)]
struct Counters {
    fields: u32,
    tags: u32,
    relations: u32,
    actionability: u32,
}

impl Counters {
    fn add(&mut self, base: &Resource, head: &Resource) -> Result<(), ReleaseError> {
        self.fields = add_count(self.fields, entry_changes(&base.fields, &head.fields))?;
        self.tags = add_count(self.tags, entry_changes(&base.tags, &head.tags))?;
        self.relations = add_count(
            self.relations,
            base.relations.symmetric_difference(&head.relations).count(),
        )?;
        self.actionability = add_count(
            self.actionability,
            usize::from(base.actionable != head.actionable),
        )?;
        Ok(())
    }
}

fn add_count(total: u32, add: usize) -> Result<u32, ReleaseError> {
    decision::checked_sum(total, add).ok_or(ReleaseError::CounterOverflow)
}

fn validate(capture: &Capture) -> Result<(), ReleaseError> {
    let mut counts: BTreeMap<&Kind, usize> = BTreeMap::new();
    for key in capture.resources.keys() {
        if !capture.kinds.contains_key(&key.kind) {
            return Err(ReleaseError::UndeclaredKind(key.kind.clone()));
        }
        let count = counts.entry(&key.kind).or_insert(0);
        *count = count
            .checked_add(1)
            .ok_or_else(|| ReleaseError::CountOverflow(key.kind.clone()))?;
    }
    for (kind, presence) in &capture.kinds {
        let observed = counts.get(kind).copied().unwrap_or(0);
        let inner_observed = decision::checked_count(observed)
            .ok_or_else(|| ReleaseError::CountOverflow(kind.clone()))?;
        if !fits(*presence, inner_observed) {
            return Err(ReleaseError::CountMismatch(kind.clone()));
        }
    }
    Ok(())
}

fn fits(presence: Presence, observed: u32) -> bool {
    match presence {
        Presence::Present(expected) | Presence::Truncated(expected) => {
            decision::count_fits(true, expected, observed)
        }
        Presence::Absent | Presence::Unsupported => decision::count_fits(false, 0, observed),
    }
}

fn known(presence: Option<&Presence>) -> bool {
    matches!(presence, Some(Presence::Absent | Presence::Present(_)))
}

fn kind_deltas(
    comparison: &Comparison<'_>,
    unproven: &BTreeSet<ResourceKey>,
) -> Result<BTreeMap<Kind, KindDelta>, ReleaseError> {
    let unproven_kinds: BTreeSet<&Kind> = unproven.iter().map(|key| &key.kind).collect();
    let all_kinds: BTreeSet<&Kind> = comparison
        .base
        .kinds
        .keys()
        .chain(comparison.head.kinds.keys())
        .collect();
    let mut kinds = BTreeMap::new();
    for kind in all_kinds {
        let proven = comparison.kind_proven(kind, &unproven_kinds);
        let delta = decision::kind_delta(
            proven,
            comparison.base.kinds.get(kind).copied(),
            comparison.head.kinds.get(kind).copied(),
        )
        .ok_or(ReleaseError::CounterOverflow)?;
        kinds.insert(kind.clone(), delta);
    }
    Ok(kinds)
}

fn coverage(base: &Capture, head: &Capture) -> Coverage {
    let mut cover = Coverage::default();
    for scope in base.scopes.keys().chain(head.scopes.keys()) {
        let proven = complete(base, scope) && complete(head, scope);
        cover
            .groups
            .entry(scope.account().clone())
            .or_default()
            .entry(scope.region().clone())
            .or_default()
            .entry(scope.service().clone())
            .and_modify(|all| *all = *all && proven)
            .or_insert(proven);
        cover
            .services
            .entry(scope.service().clone())
            .and_modify(|all| *all = *all && proven)
            .or_insert(proven);
    }
    cover
}

fn complete(capture: &Capture, scope: &ScopeKey) -> bool {
    capture.scopes.get(scope) == Some(&ScopeOutcome::Complete)
}

fn covered(cover: &Coverage, account: &AccountId, region: &Region, service: &ServiceId) -> bool {
    cover
        .groups
        .get(account)
        .and_then(|regions| regions.get(region))
        .and_then(|services| services.get(service))
        .copied()
        .unwrap_or(false)
}

fn scope_changes(base: &Capture, head: &Capture) -> BTreeMap<ScopeKey, ScopeTransition> {
    let mut changes = BTreeMap::new();
    for (scope, base_outcome) in &base.scopes {
        let head_outcome = head.scopes.get(scope).copied();
        if head_outcome != Some(*base_outcome) {
            changes.insert(
                scope.clone(),
                ScopeTransition {
                    base: Some(*base_outcome),
                    head: head_outcome,
                },
            );
        }
    }
    for (scope, head_outcome) in &head.scopes {
        if !base.scopes.contains_key(scope) {
            changes.insert(
                scope.clone(),
                ScopeTransition {
                    base: None,
                    head: Some(*head_outcome),
                },
            );
        }
    }
    changes
}

fn entry_changes(base: &BTreeMap<String, String>, head: &BTreeMap<String, String>) -> usize {
    base.iter()
        .filter(|(name, value)| head.get(*name) != Some(*value))
        .chain(head.iter().filter(|(name, _)| !base.contains_key(*name)))
        .count()
}
