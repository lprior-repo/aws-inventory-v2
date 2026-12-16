use std::collections::{BTreeMap, BTreeSet};

use inventory_core::inventory::{
    AccountId, Kind, Region, ResourceKey, ScopeKey, ScopeOutcome, ServiceId,
};

mod decision;
#[cfg(kani)]
mod proofs;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollectionMode {
    Full,
    Sampled,
}

/// Public metadata that lets a delta be reproduced: the same seed and mode must
/// produce the same identity set from the same collector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reproduction {
    pub seed: u64,
    pub mode: CollectionMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    /// The kind was observed and holds no resources.
    Absent,
    /// The kind was observed and holds exactly this many resources.
    Present(u32),
    /// The kind cannot be collected. Its resources are unknown, not zero.
    Unsupported,
    /// A collection limit stopped the kind after exactly this many resources.
    /// The total is unknown, so neither absence nor an exact count is claimed.
    Truncated(u32),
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
    pub resources: BTreeMap<ResourceKey, Resource>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KindDelta {
    Changed(i64),
    Unchanged,
    /// At least one side cannot be collected.
    Unsupported,
    /// At least one side stopped at a collection limit.
    LimitReached,
    /// At least one side does not declare the kind at all.
    Unobserved,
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
    /// Identities present on at least one side whose presence or content is not
    /// decidable: their scope or kind is not fully observed on both sides.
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

/// `account -> region -> service -> all scopes Complete`. Owned keys keep lookups
/// free of cross-capture lifetime constraints.
type Coverage = BTreeMap<AccountId, BTreeMap<Region, BTreeMap<ServiceId, bool>>>;

pub fn delta(base: &Capture, head: &Capture) -> Result<Delta, ReleaseError> {
    if base.reproduction.mode != head.reproduction.mode {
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
        cover_base: coverage(base),
        cover_head: coverage(head),
        services: services(base, head),
    };

    let mut kinds = BTreeMap::new();
    for kind in base.kinds.keys().chain(head.kinds.keys()) {
        kinds.entry(kind.clone()).or_insert_with(|| {
            kind_delta(base.kinds.get(kind).copied(), head.kinds.get(kind).copied())
        });
    }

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
    cover_base: Coverage,
    cover_head: Coverage,
    services: BTreeMap<Kind, Option<ServiceId>>,
}

impl Comparison<'_> {
    /// An identity is decidable only when its kind is observed on both sides and
    /// the scope that produces it is fully `Complete` on both sides.
    fn identity_comparable(&self, key: &ResourceKey) -> bool {
        let Some(Some(service)) = self.services.get(&key.kind) else {
            return false;
        };
        decision::comparable(
            covered(&self.cover_base, &key.account, &key.region, service),
            covered(&self.cover_head, &key.account, &key.region, service),
            known(self.base.kinds.get(&key.kind)),
            known(self.head.kinds.get(&key.kind)),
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
        *counts.entry(&key.kind).or_default() += 1;
    }
    for (kind, presence) in &capture.kinds {
        let observed = counts.get(kind).copied().unwrap_or(0);
        let observed = decision::checked_count(observed)
            .ok_or_else(|| ReleaseError::CountOverflow(kind.clone()))?;
        if !fits(*presence, observed) {
            return Err(ReleaseError::CountMismatch(kind.clone()));
        }
    }
    Ok(())
}

/// `Unsupported` and `Truncated` kinds carry no declared count, so any resource
/// under them is a contradiction rather than a count.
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

fn effective(presence: Presence) -> u32 {
    match presence {
        Presence::Present(count) => count,
        Presence::Absent | Presence::Unsupported | Presence::Truncated(_) => 0,
    }
}

fn kind_delta(base: Option<Presence>, head: Option<Presence>) -> KindDelta {
    match (base, head) {
        (None, _) | (_, None) => KindDelta::Unobserved,
        (Some(Presence::Unsupported), _) | (_, Some(Presence::Unsupported)) => {
            KindDelta::Unsupported
        }
        (Some(Presence::Truncated(_)), _) | (_, Some(Presence::Truncated(_))) => {
            KindDelta::LimitReached
        }
        (Some(base), Some(head)) => match decision::count_delta(effective(base), effective(head)) {
            0 => KindDelta::Unchanged,
            change => KindDelta::Changed(change),
        },
    }
}

fn services(base: &Capture, head: &Capture) -> BTreeMap<Kind, Option<ServiceId>> {
    let mut services = BTreeMap::new();
    for kind in base.kinds.keys().chain(head.kinds.keys()) {
        services
            .entry(kind.clone())
            .or_insert_with(|| service_of(kind));
    }
    services
}

/// The service segment of a `namespace::service::name` kind.
fn service_of(kind: &Kind) -> Option<ServiceId> {
    ServiceId::parse(kind.as_str().split("::").nth(1)?).ok()
}

fn coverage(capture: &Capture) -> Coverage {
    let mut cover = Coverage::new();
    for (scope, outcome) in &capture.scopes {
        let complete = *outcome == ScopeOutcome::Complete;
        cover
            .entry(scope.account().clone())
            .or_default()
            .entry(scope.region().clone())
            .or_default()
            .entry(scope.service().clone())
            .and_modify(|all| *all &= complete)
            .or_insert(complete);
    }
    cover
}

fn covered(cover: &Coverage, account: &AccountId, region: &Region, service: &ServiceId) -> bool {
    cover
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
    let differing = base
        .iter()
        .filter(|(name, value)| head.get(*name) != Some(*value))
        .count();
    let one_sided = head.keys().filter(|name| !base.contains_key(*name)).count();
    differing + one_sided
}
