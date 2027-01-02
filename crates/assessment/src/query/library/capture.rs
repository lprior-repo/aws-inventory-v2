use super::capture_decision::{self, Fold, KeyOutcome, Reason, ScopeFold};
use super::projection::{
    CapturedCoverage, CapturedDetail, CapturedInventory, CapturedResource, CapturedScope,
    CoverageFailure, DetailMissingReason, MAX_CAPTURED_BYTES, MAX_CAPTURED_RESOURCES,
    MAX_CAPTURED_SCOPES, ProjectionError, Subject,
};
use super::subject_fields::SubjectRegistration;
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

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlannedRoot {
    pub service: ServiceId,
    pub operation: OperationId,
    pub branch: Option<String>,
}

pub fn catalog_matches(contract: &NativeReadContract, catalog: &RuntimeCatalog<'_>) -> bool {
    contract.catalog_digest == *catalog.source_digest()
}

pub fn planned_roots(
    catalog: &RuntimeCatalog<'_>,
    subject: Subject,
) -> Result<Vec<PlannedRoot>, Reason> {
    let index = ExecutionIndex::build(catalog).map_err(|_| Reason::UnsupportedSchema)?;
    let mut roots = BTreeSet::new();
    for stage in index.roots() {
        let resolved_stage = index.stage(*stage).ok_or(Reason::UnsupportedSchema)?;
        let plan = index
            .plan(resolved_stage.plan_id())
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
            branch: resolved_stage
                .branch()
                .map(|branch| branch.discriminator.clone()),
        });
    }
    Ok(roots.into_iter().collect())
}

pub fn root_operations(
    planned: &[PlannedRoot],
) -> Result<Option<Vec<(ServiceId, OperationId)>>, Reason> {
    let operations = planned
        .iter()
        .map(|root| (root.service.clone(), root.operation.clone()))
        .collect::<BTreeSet<_>>();
    if operations.is_empty() {
        return Ok(None);
    }
    if capture_decision::over(operations.len(), MAX_SCOPE_OPERATIONS) {
        return Err(Reason::UnsupportedSchema);
    }
    Ok(Some(operations.into_iter().collect()))
}

#[must_use]
pub const fn key_outcome(outcome: ScopeOutcome) -> KeyOutcome {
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

#[must_use]
pub fn planned_key(account: &AccountId, region: &Region, root: &PlannedRoot) -> Option<Vec<u8>> {
    let key = ScopeKey::new(
        account.clone(),
        region.clone(),
        root.service.clone(),
        root.operation.clone(),
        None,
    )
    .ok()?;
    let inner_key = match &root.branch {
        Some(branch) => key.with_branch(branch.clone()).ok()?,
        None => key,
    };
    encode_scope_key(&inner_key).ok()
}

type Pair<'a> = (&'a AccountId, &'a Region);

#[must_use]
pub fn captured_coverage(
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

#[must_use]
pub fn early_gate(observed: &[CapturedScope]) -> Option<Reason> {
    capture_decision::early_gate(
        observed.len(),
        observed
            .iter()
            .all(|scope| scope.coverage() == CapturedCoverage::Complete),
    )
}

#[must_use]
pub fn captured_scopes(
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

#[must_use]
pub const fn captured_detail() -> CapturedDetail {
    CapturedDetail::Missing(DetailMissingReason::NotCaptured)
}

pub fn resource_charge(key: &ResourceKey, record: &Record) -> usize {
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

pub fn complete_capture(
    contract: NativeReadContract,
    registration: &SubjectRegistration,
    kind: &Kind,
    observed: Vec<CapturedScope>,
    resources: Vec<(ResourceKey, Record)>,
) -> Result<CapturedInventory, Reason> {
    let capture = build_capture(contract, registration, kind, observed, resources)?;
    if capture.scopes().is_empty()
        || !capture
            .scopes()
            .iter()
            .all(|scope| scope.coverage() == CapturedCoverage::Complete)
    {
        return Err(Reason::CoverageIncomplete);
    }
    Ok(capture)
}

pub fn build_capture(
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
    let inner_resources = resources
        .into_iter()
        .map(|(key, record)| CapturedResource::new(key, record, captured_detail()))
        .collect();
    CapturedInventory::new(
        contract,
        vec![registration.schema.to_owned()],
        vec![registration.field.clone()],
        scopes,
        inner_resources,
    )
    .map_err(|error| match error {
        ProjectionError::Limit | ProjectionError::Allocation => {
            capture_decision::capture_limit(scope_count, MAX_CAPTURED_SCOPES)
        }
        ProjectionError::InvalidContract => Reason::DbUnavailable,
        ProjectionError::DuplicateSchema
        | ProjectionError::InvalidSubjectField
        | ProjectionError::UnsupportedSchema
        | ProjectionError::ConflictingScope
        | ProjectionError::MissingScope
        | ProjectionError::ConflictingIdentity
        | ProjectionError::RecordFieldType
        | ProjectionError::MalformedRecord
        | ProjectionError::UnsupportedDetail
        | ProjectionError::Snapshot(_)
        | ProjectionError::Schema(_)
        | ProjectionError::Record(_) => Reason::InvalidStoredData,
    })
}

#[must_use]
pub fn read_refusal(error: &NativeReadError) -> Option<Reason> {
    match error {
        NativeReadError::SnapshotExpired => Some(Reason::SnapshotExpired),
        NativeReadError::Sql(_) | NativeReadError::View(inventory_read::StoreError::Sql(_)) => {
            Some(Reason::DbUnavailable)
        }
        NativeReadError::ResourceBudget => Some(Reason::TooLarge),
        NativeReadError::Options
        | NativeReadError::Backend
        | NativeReadError::Filter
        | NativeReadError::PageBudget
        | NativeReadError::Contract
        | NativeReadError::View(_) => None,
    }
}

pub type Outcome<T> = Result<Result<T, Reason>, NativeReadError>;

const fn max_pages(max_rows: usize, page_rows: usize) -> usize {
    match max_rows.checked_div(page_rows) {
        Some(pages) => pages.saturating_add(1),
        None => usize::MAX,
    }
}

const MAX_SCOPE_PAGES: usize = max_pages(MAX_CAPTURED_SCOPES, MAX_PAGE_LIMIT);
const MAX_RESOURCE_PAGES: usize = MAX_CAPTURED_RESOURCES.saturating_add(1);

pub async fn read_scopes(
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
    for _ in 0..MAX_SCOPE_PAGES {
        let page = snapshot
            .latest_scope_outcomes(&filter, after.as_deref(), MAX_PAGE_LIMIT)
            .await?;
        if capture_decision::over(
            rows.len().saturating_add(page.rows.len()),
            MAX_CAPTURED_SCOPES,
        ) {
            return Ok(Err(Reason::TooManyScopes));
        }
        rows.extend(page.rows);
        match page.next {
            Some(next) => after = Some(next),
            None => return Ok(Ok(rows)),
        }
    }
    Ok(Err(Reason::TooManyScopes))
}

const RESOURCE_PAGE: NativePageBudget = NativePageBudget {
    max_rows: 1_000,
    max_bytes: 16_777_216,
};
const MAX_RESOURCE_BYTES: usize = 33_554_432;
const MAX_DETAIL_PAGE_BYTES: usize = 67_108_864;

pub async fn read_resources(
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
    for _ in 0..MAX_RESOURCE_PAGES {
        let page = snapshot
            .page(&filter, after.as_ref(), RESOURCE_PAGE)
            .await?;
        let keys = page.rows.into_iter().map(|row| row.key).collect::<Vec<_>>();
        let details = read_detail_page(snapshot, &filter, &keys, bytes).await?;
        if let Some(reason) = append_details(details, &mut resources, &mut count, &mut bytes) {
            return Ok(Err(reason));
        }
        match page.next {
            Some(next) => after = Some(next),
            None => return Ok(Ok(resources)),
        }
    }
    Ok(Err(Reason::TooManyRows))
}

fn append_details(
    details: Vec<inventory_read::StoredResource>,
    resources: &mut Vec<(ResourceKey, Record)>,
    count: &mut usize,
    bytes: &mut usize,
) -> Option<Reason> {
    for resource in details {
        let charge = resource_charge(&resource.key, &resource.record);
        match capture_decision::scan_step(
            *count,
            *bytes,
            charge,
            MAX_CAPTURED_RESOURCES,
            MAX_CAPTURED_BYTES,
        ) {
            Ok((rows, total)) => (*count, *bytes) = (rows, total),
            Err(reason) => return Some(reason),
        }
        resources.push((resource.key, resource.record));
    }
    None
}

async fn read_detail_page(
    snapshot: &mut NativeSnapshot,
    filter: &NativeFilter,
    keys: &[ResourceKey],
    bytes: usize,
) -> Result<Vec<inventory_read::StoredResource>, NativeReadError> {
    let mut details = snapshot
        .details(
            filter,
            keys,
            MAX_RESOURCE_BYTES,
            MAX_DETAIL_PAGE_BYTES.min(MAX_CAPTURED_BYTES.saturating_sub(bytes).max(1)),
        )
        .await?;
    if details.len() != keys.len() {
        return Err(NativeReadError::View(inventory_read::StoreError::StoredRow));
    }
    details.sort_unstable_by(|left, right| left.key.cmp(&right.key));
    Ok(details)
}

#[cfg(test)]
mod tests;
