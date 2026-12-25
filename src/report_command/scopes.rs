//! `Select`'s section scopes (decision 2 of specs/tla/client_report): one
//! root scope per (account, region, service, operation) of the selection,
//! from the same rows whichever source they came from. Pure.

use super::decision::{self, Reason, Refusal, refuse};
use crate::snapshot_command::plan::fold_outcome;
use inventory_core::{
    catalog::runtime::{CallablePlan, ExecutionIndex, PlanPurpose, RuntimeCatalog},
    inventory::{
        AccountId, Kind, OperationId, Region, ResourceKey, ScopeKey, ScopeOutcome, ServiceId,
    },
};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) type Operation = (ServiceId, OperationId);

/// One stored root-scope outcome: a database row (`latest_scope_outcomes`,
/// `roots_only`) or a `.snap` sweep coverage entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ScopeRow {
    pub account: AccountId,
    pub region: Region,
    pub service: ServiceId,
    pub operation: OperationId,
    pub outcome: ScopeOutcome,
}

/// The catalog's enumeration operations per kind: the root ones (no parent
/// binding), and for a kind with none, the operation that names its orphan
/// scope.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Plans {
    pub roots: BTreeMap<Kind, BTreeSet<Operation>>,
    pub fallback: BTreeMap<Kind, Operation>,
}

impl Plans {
    /// Every root enumeration operation of any kind.
    pub(crate) fn root_operations(&self) -> BTreeSet<&Operation> {
        self.roots.values().flatten().collect()
    }
}

fn operation(service: &str, operation: &str) -> Result<Operation, Refusal> {
    let invalid = |_| {
        refuse(
            Reason::Catalog,
            format!("catalog plan {service}.{operation}"),
        )
    };
    Ok((
        ServiceId::parse(service).map_err(invalid)?,
        OperationId::parse(operation).map_err(invalid)?,
    ))
}

/// The root stages of the catalog's execution index (as the query library
/// plans them), and every other enumeration plan as a fallback.
pub(crate) fn plans(catalog: &RuntimeCatalog<'_>) -> Result<Plans, Refusal> {
    let broken = || refuse(Reason::Catalog, "the catalog's execution index is invalid");
    let index = ExecutionIndex::build(catalog).map_err(|_| broken())?;
    let mut plans = Plans::default();
    for stage in index.roots() {
        let stage = index.stage(*stage).ok_or_else(broken)?;
        let plan = index.plan(stage.plan_id()).ok_or_else(broken)?;
        if matches!(plan.purpose(), PlanPurpose::Enumeration) {
            let operation = operation(plan.service_name(), plan.operation_name())?;
            for kind in emitted_kinds(plan) {
                plans
                    .roots
                    .entry(kind.clone())
                    .or_default()
                    .insert(operation.clone());
            }
        }
    }
    for plan in catalog.plans() {
        if matches!(plan.purpose(), PlanPurpose::Enumeration) {
            let candidate = operation(plan.service_name(), plan.operation_name())?;
            for kind in emitted_kinds(plan) {
                if plans.roots.contains_key(kind) {
                    continue;
                }
                let slot = plans
                    .fallback
                    .entry(kind.clone())
                    .or_insert_with(|| candidate.clone());
                if candidate < *slot {
                    slot.clone_from(&candidate);
                }
            }
        }
    }
    Ok(plans)
}

/// Every kind an enumeration plan can emit: each resource emission's kind
/// and the variant kinds of its classification.
fn emitted_kinds<'p>(plan: &'p CallablePlan<'_>) -> impl Iterator<Item = &'p Kind> + 'p {
    plan.resource_emissions().iter().flat_map(|emission| {
        std::iter::once(emission.kind()).chain(
            emission
                .classification()
                .into_iter()
                .flat_map(|classification| classification.variants.iter().map(|(_, kind)| kind)),
        )
    })
}

/// The section scope rows of a `.snap` file: its sweep coverage entries
/// whose (service, operation) is a root enumeration operation, in the
/// `--account` selection.
pub(crate) fn snapshot_rows(
    entries: impl IntoIterator<Item = ScopeRow>,
    plans: &Plans,
    account: Option<&AccountId>,
) -> Vec<ScopeRow> {
    let roots = plans.root_operations();
    entries
        .into_iter()
        .filter(|row| account.is_none_or(|account| row.account == *account))
        .filter(|row| roots.contains(&(row.service.clone(), row.operation.clone())))
        .collect()
}

type Pair = (AccountId, Region);

/// One scope of the section and its outcome.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SectionScope {
    pub key: ScopeKey,
    pub outcome: ScopeOutcome,
}

/// `section_scopes`: per (account, region) of the selection, every root
/// enumeration operation of every kind holding a selected resource or a
/// stored root outcome there. Its outcome is the fold of its stored keys,
/// or `Unobserved` for a gap (no key). A kind with a resource there and no
/// root operation at all is an orphan: `Unobserved` under its enumeration
/// operation, whatever else is stored for that operation. Rows of other
/// operations are ignored. `rows` and `resources` are already the selection.
pub(crate) fn section_scopes<'a>(
    rows: &[ScopeRow],
    resources: impl IntoIterator<Item = &'a ResourceKey>,
    plans: &Plans,
) -> Result<Vec<SectionScope>, Refusal> {
    let mut kinds_of: BTreeMap<&Operation, Vec<&Kind>> = BTreeMap::new();
    for (kind, operations) in &plans.roots {
        for operation in operations {
            kinds_of.entry(operation).or_default().push(kind);
        }
    }
    let mut folded: BTreeMap<(Pair, Operation), ScopeOutcome> = BTreeMap::new();
    let mut present: BTreeSet<(Pair, &Kind)> = BTreeSet::new();
    for row in rows {
        let operation = (row.service.clone(), row.operation.clone());
        let Some(kinds) = kinds_of.get(&operation) else {
            continue;
        };
        let pair = (row.account.clone(), row.region.clone());
        present.extend(kinds.iter().map(|kind| (pair.clone(), *kind)));
        folded
            .entry((pair, operation))
            .and_modify(|outcome| *outcome = fold_outcome(*outcome, row.outcome))
            .or_insert(row.outcome);
    }
    let mut orphans: BTreeSet<(Pair, &Kind)> = BTreeSet::new();
    for key in resources {
        let entry = ((key.account.clone(), key.region.clone()), &key.kind);
        if plans.roots.contains_key(&key.kind) {
            present.insert(entry);
        } else {
            orphans.insert(entry);
        }
    }
    let mut scopes: BTreeMap<(Pair, Operation), ScopeOutcome> = BTreeMap::new();
    for (pair, kind) in present {
        for operation in plans.roots.get(kind).into_iter().flatten() {
            let key = (pair.clone(), operation.clone());
            let outcome =
                decision::scope_state(folded.get(&key).copied(), ScopeOutcome::Unobserved);
            scopes.insert(key, outcome);
        }
    }
    for (pair, kind) in orphans {
        let operation = plans.fallback.get(kind).ok_or_else(|| {
            refuse(
                Reason::Catalog,
                format!(
                    "stored kind {} has no enumeration plan in --catalog",
                    kind.as_str()
                ),
            )
        })?;
        scopes.insert((pair, operation.clone()), ScopeOutcome::Unobserved);
    }
    scopes
        .into_iter()
        .map(|(((account, region), (service, operation)), outcome)| {
            let key = ScopeKey::new(account, region, service, operation, None)
                .map_err(|error| refuse(Reason::Catalog, error.to_string()))?;
            Ok(SectionScope { key, outcome })
        })
        .collect()
}

/// The fixed explanation of a scope that is not complete (1 to 1,024 bytes).
pub(crate) const fn explanation(outcome: ScopeOutcome) -> &'static str {
    match outcome {
        ScopeOutcome::Complete => "complete",
        ScopeOutcome::Partial => "the latest sweep of this scope stored only part of its results",
        ScopeOutcome::Inaccessible => "the latest sweep of this scope was denied access",
        ScopeOutcome::Unsupported => {
            "the latest sweep found this operation unsupported in this scope"
        }
        ScopeOutcome::Failed => "the latest sweep of this scope failed",
        ScopeOutcome::Unobserved => {
            "no complete stored root outcome covers this scope, so its resources are not known to be complete"
        }
    }
}

#[cfg(test)]
mod tests;
