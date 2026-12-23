//! `ReadScopes`, `ReadPage` and `Capture` of the model: pure folding and
//! capture construction, plus the thin shell that reads one native snapshot.

use super::decision::{self, Fold, KeyOutcome, Reason, ScopeFold};
use inventory_assessment::query::library::{
    projection::{
        CapturedCoverage, CapturedDetail, CapturedInventory, CapturedResource, CapturedScope,
        CoverageFailure, DetailMissingReason, MAX_CAPTURED_BYTES, MAX_CAPTURED_RESOURCES,
        MAX_CAPTURED_SCOPES, ProjectionError, Subject,
    },
    subject_fields::SubjectRegistration,
};
use inventory_core::{
    catalog::runtime::{ExecutionIndex, PlanPurpose, RuntimeCatalog},
    inventory::{
        AccountId, Kind, OperationId, Region, ResourceKey, ScopeKey, ScopeOutcome, ServiceId,
        page_charge::encode_scope_key,
    },
    record::Record,
};
use inventory_read::{
    model::MAX_PAGE_LIMIT,
    native::{NativeFilter, NativePageBudget, NativeReadContract, NativeReadError, NativeSnapshot},
    pg::{MAX_SCOPE_OPERATIONS, ScopeOutcomeFilter, StoredScopeOutcome},
};
use std::collections::{BTreeMap, BTreeSet};

/// One planned root enumeration key of a subject: plan x branch.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct PlannedRoot {
    pub service: ServiceId,
    pub operation: OperationId,
    pub branch: Option<String>,
}

/// The stored catalog must be the catalog whose field ids decode the records.
pub(crate) fn catalog_matches(contract: &NativeReadContract, catalog: &RuntimeCatalog<'_>) -> bool {
    contract.catalog_digest == *catalog.source_digest()
}

/// Root stages (enumeration plans with no parent binding) whose plan emits
/// the subject's catalog kind: one key per branch, or the unbranched key.
pub(crate) fn planned_roots(
    catalog: &RuntimeCatalog<'_>,
    subject: Subject,
) -> Result<Vec<PlannedRoot>, Reason> {
    let index = ExecutionIndex::build(catalog).map_err(|_| Reason::UnsupportedSchema)?;
    let mut roots = BTreeSet::new();
    for stage in index.roots() {
        let stage = index.stage(*stage).ok_or(Reason::UnsupportedSchema)?;
        let plan = index
            .plan(stage.plan_id())
            .ok_or(Reason::UnsupportedSchema)?;
        if plan.kind().as_str() != subject.catalog_kind()
            || !matches!(plan.purpose(), PlanPurpose::Enumeration)
        {
            continue;
        }
        roots.insert(PlannedRoot {
            service: ServiceId::parse(plan.service_name())
                .map_err(|_| Reason::UnsupportedSchema)?,
            operation: OperationId::parse(plan.operation_name())
                .map_err(|_| Reason::UnsupportedSchema)?,
            branch: stage.branch().map(|branch| branch.discriminator.clone()),
        });
    }
    Ok(roots.into_iter().collect())
}

/// The `(service, operation)` filter of the scope read, or `None` when the
/// subject has no root plan: an empty filter would select every operation.
pub(crate) fn root_operations(
    planned: &[PlannedRoot],
) -> Result<Option<Vec<(ServiceId, OperationId)>>, Reason> {
    let operations = planned
        .iter()
        .map(|root| (root.service.clone(), root.operation.clone()))
        .collect::<BTreeSet<_>>();
    if operations.is_empty() {
        return Ok(None);
    }
    if decision::over(operations.len(), MAX_SCOPE_OPERATIONS) {
        return Err(Reason::UnsupportedSchema);
    }
    Ok(Some(operations.into_iter().collect()))
}

pub(crate) const fn key_outcome(outcome: ScopeOutcome) -> KeyOutcome {
    match outcome {
        ScopeOutcome::Complete => KeyOutcome::Complete,
        ScopeOutcome::Partial => KeyOutcome::Partial,
        ScopeOutcome::Inaccessible
        | ScopeOutcome::Unsupported
        | ScopeOutcome::Failed
        | ScopeOutcome::Unobserved => KeyOutcome::Other,
    }
}

const fn coverage(fold: Fold) -> CapturedCoverage {
    match fold {
        Fold::Complete => CapturedCoverage::Complete,
        Fold::MissingScope => CapturedCoverage::Unknown(CoverageFailure::MissingScope),
        Fold::Partial => CapturedCoverage::Unknown(CoverageFailure::Partial),
        Fold::Failed => CapturedCoverage::Unknown(CoverageFailure::Failed),
    }
}

/// The encoded root key a plan writes for one account and region.
fn planned_key(account: &AccountId, region: &Region, root: &PlannedRoot) -> Option<Vec<u8>> {
    let key = ScopeKey::new(
        account.clone(),
        region.clone(),
        root.service.clone(),
        root.operation.clone(),
        None,
    )
    .ok()?;
    let key = match &root.branch {
        Some(branch) => key.with_branch(branch.clone()).ok()?,
        None => key,
    };
    encode_scope_key(&key).ok()
}

type Pair<'a> = (&'a AccountId, &'a Region);

/// `captured_coverage`: one scope per (account, region) holding any stored
/// root key of the subject, folded over every row of that pair and checked
/// for every planned root key. Order of `rows` never matters.
pub(crate) fn captured_coverage(
    rows: &[StoredScopeOutcome],
    planned: &[PlannedRoot],
    kind: &Kind,
) -> Vec<CapturedScope> {
    let mut pairs: BTreeMap<Pair<'_>, (ScopeFold, BTreeSet<&[u8]>)> = BTreeMap::new();
    for row in rows {
        let (fold, keys) = pairs.entry((&row.account, &row.region)).or_default();
        *fold = fold.add(key_outcome(row.outcome));
        keys.insert(&row.scope_key);
    }
    pairs
        .into_iter()
        .map(|((account, region), (fold, keys))| {
            let missing = planned.iter().any(|root| {
                planned_key(account, region, root).is_none_or(|key| !keys.contains(key.as_slice()))
            });
            CapturedScope::new(
                account.clone(),
                region.clone(),
                kind.clone(),
                coverage(fold.finish(missing)),
            )
        })
        .collect()
}

/// The early gate over the folded observed scopes.
pub(crate) fn early_gate(observed: &[CapturedScope]) -> Option<Reason> {
    decision::early_gate(
        observed.len(),
        observed
            .iter()
            .all(|scope| scope.coverage() == CapturedCoverage::Complete),
    )
}

/// `captured_scopes`: the observed scopes plus `Unknown(MissingScope)` for
/// every (account, region) holding a stored resource but no observed root
/// scope. Never Complete for an unobserved pair.
pub(crate) fn captured_scopes(
    mut observed: Vec<CapturedScope>,
    resources: &[ResourceKey],
    kind: &Kind,
) -> Vec<CapturedScope> {
    let seen = observed
        .iter()
        .map(|scope| (scope.account().clone(), scope.region().clone()))
        .collect::<BTreeSet<_>>();
    let orphans = resources
        .iter()
        .map(|key| (key.account.clone(), key.region.clone()))
        .filter(|pair| !seen.contains(pair))
        .collect::<BTreeSet<_>>();
    observed.extend(orphans.into_iter().map(|(account, region)| {
        CapturedScope::new(
            account,
            region,
            kind.clone(),
            CapturedCoverage::Unknown(CoverageFailure::MissingScope),
        )
    }));
    observed
}

/// Detail evidence is not stored, so none is ever claimed.
pub(crate) const fn captured_detail() -> CapturedDetail {
    CapturedDetail::Missing(DetailMissingReason::NotCaptured)
}

/// The bytes `CapturedInventory::new` charges one resource: its key and record.
pub(crate) fn resource_charge(key: &ResourceKey, record: &Record) -> usize {
    [
        key.account.as_str().len(),
        key.region.as_str().len(),
        key.kind.as_str().len(),
        key.id.as_str().len(),
        record.as_bytes().len(),
    ]
    .into_iter()
    .fold(0, usize::saturating_add)
}

/// Pure `Capture`: scopes with orphans, every detail `NotCaptured`, the
/// subject's schema and field only.
pub(crate) fn build_capture(
    contract: NativeReadContract,
    registration: &SubjectRegistration,
    kind: &Kind,
    observed: Vec<CapturedScope>,
    resources: Vec<(ResourceKey, Record)>,
) -> Result<CapturedInventory, Reason> {
    let keys = resources
        .iter()
        .map(|(key, _)| key.clone())
        .collect::<Vec<_>>();
    let scopes = captured_scopes(observed, &keys, kind);
    let scope_count = scopes.len();
    let resources = resources
        .into_iter()
        .map(|(key, record)| CapturedResource::new(key, record, captured_detail()))
        .collect();
    CapturedInventory::new(
        contract,
        vec![registration.schema.clone()],
        vec![registration.field.clone()],
        scopes,
        resources,
    )
    .map_err(|error| match error {
        ProjectionError::Limit | ProjectionError::Allocation => {
            decision::capture_limit(scope_count, MAX_CAPTURED_SCOPES)
        }
        ProjectionError::InvalidContract => Reason::DbUnavailable,
        _ => Reason::InvalidStoredData,
    })
}

/// A native read error that is a refusal rather than a failure.
pub(crate) fn read_refusal(error: &NativeReadError) -> Option<Reason> {
    match error {
        NativeReadError::SnapshotExpired => Some(Reason::SnapshotExpired),
        NativeReadError::ResourceBudget => Some(Reason::TooLarge),
        _ => None,
    }
}

pub(crate) type Outcome<T> = Result<Result<T, Reason>, NativeReadError>;

/// Every page of the subject's stored root scope keys in the selection;
/// refuses at row `MAX_CAPTURED_SCOPES + 1`.
pub(crate) async fn read_scopes(
    snapshot: &mut NativeSnapshot,
    operations: &[(ServiceId, OperationId)],
    account: Option<&AccountId>,
    region: Option<&Region>,
) -> Outcome<Vec<StoredScopeOutcome>> {
    let filter = ScopeOutcomeFilter {
        account,
        region,
        operations,
        roots_only: true,
    };
    let mut rows = Vec::new();
    let mut after: Option<Box<[u8]>> = None;
    loop {
        let page = snapshot
            .latest_scope_outcomes(&filter, after.as_deref(), MAX_PAGE_LIMIT)
            .await?;
        rows.extend(page.rows);
        if decision::over(rows.len(), MAX_CAPTURED_SCOPES) {
            return Ok(Err(Reason::TooManyScopes));
        }
        match page.next {
            Some(next) => after = Some(next),
            None => return Ok(Ok(rows)),
        }
    }
}

const RESOURCE_PAGE: NativePageBudget = NativePageBudget {
    max_rows: 1_000,
    max_bytes: 16_777_216,
};
const MAX_RESOURCE_BYTES: usize = 33_554_432;
const MAX_DETAIL_PAGE_BYTES: usize = 67_108_864;

/// Every stored resource of the subject in the selection, stale rows
/// included, in key order; refuses past the row or byte cap, never a prefix.
pub(crate) async fn read_resources(
    snapshot: &mut NativeSnapshot,
    kind: &Kind,
    account: Option<&AccountId>,
    region: Option<&Region>,
) -> Outcome<Vec<(ResourceKey, Record)>> {
    let filter = NativeFilter {
        account: account.cloned(),
        region: region.cloned(),
        kind: Some(kind.clone()),
        ..NativeFilter::default()
    };
    let mut resources = Vec::new();
    let (mut count, mut bytes) = (0_usize, 0_usize);
    let mut after: Option<ResourceKey> = None;
    loop {
        let page = snapshot
            .page(&filter, after.as_ref(), RESOURCE_PAGE)
            .await?;
        let keys = page.rows.into_iter().map(|row| row.key).collect::<Vec<_>>();
        let mut details = snapshot
            .details(&filter, &keys, MAX_RESOURCE_BYTES, MAX_DETAIL_PAGE_BYTES)
            .await?;
        if details.len() != keys.len() {
            return Err(NativeReadError::View(inventory_read::StoreError::StoredRow));
        }
        details.sort_unstable_by(|left, right| left.key.cmp(&right.key));
        for resource in details {
            let charge = resource_charge(&resource.key, &resource.record);
            match decision::scan_step(
                count,
                bytes,
                charge,
                MAX_CAPTURED_RESOURCES,
                MAX_CAPTURED_BYTES,
            ) {
                Ok((rows, total)) => (count, bytes) = (rows, total),
                Err(reason) => return Ok(Err(reason)),
            }
            resources.push((resource.key, resource.record));
        }
        match page.next {
            Some(next) => after = Some(next),
            None => return Ok(Ok(resources)),
        }
    }
}

#[cfg(test)]
mod tests;
