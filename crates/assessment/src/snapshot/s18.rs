#[cfg(flux)]
extern crate flux_core;

mod decision;
mod identity;

use super::base::SnapshotIdentity;
use super::s01::{SectionDirectory, SectionKind};
use super::s02::{SweepCompletion, SweepMode, SweepSnapshot};
use super::s05::{Endpoint, EndpointEvidence, EndpointEvidenceSet};
use super::s06::{AuthoritySnapshot, MAX_RESOURCE_COUNT};
use inventory_core::catalog::runtime::{Emission, PlanPurpose, PlanScope, RuntimeCatalog};
use inventory_core::inventory::{AccountId, EpochMillis, Kind, Observation, OperationId, Region, ResourceKey, ScopeOutcome, ServiceId};
use sha2::{Digest, Sha256};

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int, matches: int))]
#[cfg_attr(flux, flux::invariant(
    (code == 0 || code == 1) ==> matches == 0,
    code == 2 ==> matches == 1,
    code == 3 ==> matches > 1,
))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resolution {
    #[cfg_attr(flux, flux::variant(Resolution[0, 0]))]
    Pending,
    #[cfg_attr(flux, flux::variant(Resolution[1, 0]))]
    Unresolved,
    Resolved(ResourceKey),
    #[cfg_attr(flux, flux::variant((usize[@count]) -> Resolution[3, count]))]
    Ambiguous { matches: usize },
}

impl Resolution {
    pub const fn is_success(&self) -> bool {
        matches!(self, Self::Resolved(_))
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(pending => ensures pending == (*resolution is Pending),))]
#[cfg_attr(flux, flux::sig(fn(resolution: &Resolution[@code, @matches]) -> bool[code == 0]))]
fn resolution_is_pending(resolution: &Resolution) -> bool {
    matches!(resolution, Resolution::Pending)
}

#[cfg_attr(flux, flux::sig(fn(
    resolution: &strg Resolution[@old_code, @old_matches],
    candidate_count: usize,
) ensures *resolution: Resolution[
    if old_code != 0 { old_code }
    else if candidate_count == 0 { 1 }
    else if candidate_count == 1 { 2 }
    else { 3 },
    if old_code != 0 { old_matches }
    else { if candidate_count == 1 { 1 } else { candidate_count } }
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(() => ensures
    (*old(resolution) is Pending) && candidate_count == 0
        ==> *final(resolution) is Unresolved,
    (*old(resolution) is Pending) && candidate_count == 1
        ==> (*final(resolution) is Resolved),
    (*old(resolution) is Pending) && candidate_count > 1
        ==> (*final(resolution) is Ambiguous
            && (*final(resolution))->Ambiguous_0 == candidate_count),
    !(*old(resolution) is Pending) ==> *final(resolution) == *old(resolution),
))]
fn publish_pending_resolution(
    resolution: &mut Resolution,
    candidate_count: usize,
    candidate: Option<Endpoint<'_>>,
) -> Result<(), SnapshotError> {
    if !resolution_is_pending(resolution) {
        return Ok(());
    }
    *resolution = match decision::classify_resolution(true, candidate_count) {
        decision::ResolutionDecision::Pending => Resolution::Pending,
        decision::ResolutionDecision::Unresolved => Resolution::Unresolved,
        decision::ResolutionDecision::Resolved(_) => {
            Resolution::Resolved(
                candidate
                    .ok_or(SnapshotError::Incomplete)?
                    .resource_key()
                    .map_err(|_| SnapshotError::Incomplete)?,
            )
        }
        decision::ResolutionDecision::Ambiguous { matches } => Resolution::Ambiguous { matches },
    };
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReferenceResult<'a> {
    reference: Endpoint<'a>,
    resolution: Resolution,
}

impl<'a> ReferenceResult<'a> {
    pub const fn reference(&self) -> Endpoint<'a> {
        self.reference
    }

    pub const fn resolution(&self) -> &Resolution {
        &self.resolution
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SnapshotError {
    #[error("snapshot replay exceeds its deterministic bound")]
    Bound,
    #[error("snapshot reference queue allocation failed")]
    Allocation,
    #[error("snapshot does not contain a verified complete inventory census")]
    Incomplete,
    #[error("snapshot catalog identity does not match the runtime catalog")]
    CatalogMismatch,
    #[error("reference index cannot replay a different snapshot generation")]
    GenerationMismatch,
}

pub const MAX_REFERENCES: usize = super::s05::MAX_SECTION_ENTRIES;
pub const MAX_SCOPES: usize = super::s06::MAX_SCOPES;
const MAX_ENUMERATION_SOURCES: usize = super::s02::MAX_SWEEP_OPERATIONS;
const MAX_ENUMERATION_KINDS: usize = super::s02::MAX_SWEEP_COVERAGE;

struct EnumerationSource {
    service: Option<ServiceId>,
    operation: Option<OperationId>,
    kinds: Box<[Kind]>,
    supported: bool,
}

fn insert_enumeration_kind(kinds: &mut Vec<Kind>, kind: &Kind) -> Result<bool, SnapshotError> {
    if kinds.iter().any(|known| known == kind) {
        return Ok(true);
    }
    if kinds.len() >= MAX_ENUMERATION_KINDS {
        return Ok(false);
    }
    kinds.try_reserve(1).map_err(|_| SnapshotError::Allocation)?;
    kinds.push(kind.clone());
    Ok(true)
}

fn find_scope_coverage<'a>(
    sweep: &'a SweepSnapshot,
    account: &AccountId,
    region: &Region,
    service: &ServiceId,
    operation: &OperationId,
) -> Option<&'a super::s02::ScopeCoverage> {
    let index = sweep.coverage().binary_search_by(|coverage| {
        (
            coverage.account(),
            coverage.region(),
            coverage.service(),
            coverage.operation(),
        )
            .cmp(&(account, region, service, operation))
    }).ok()?;
    sweep.coverage().get(index)
}
fn catalog_enumeration_sources(
    catalog: &RuntimeCatalog<'_>,
) -> Result<(Vec<EnumerationSource>, bool), SnapshotError> {
    let mut sources = Vec::new();
    let mut total_kinds = 0usize;
    for plan in catalog.plans() {
        if !matches!(plan.purpose(), PlanPurpose::Enumeration) {
            continue;
        }
        if sources.len() >= MAX_ENUMERATION_SOURCES {
            return Ok((sources, false));
        }
        let mut kinds = Vec::new();
        for emission in plan.resource_emissions().iter() {
            if !insert_enumeration_kind(&mut kinds, emission.kind())? {
                return Ok((sources, false));
            }
            if let Some(classification) = emission.classification() {
                for (_, kind) in classification.variants.iter() {
                    if !insert_enumeration_kind(&mut kinds, kind)? {
                        return Ok((sources, false));
                    }
                }
            }
        }
        total_kinds = total_kinds
            .checked_add(kinds.len())
            .ok_or(SnapshotError::Bound)?;
        if total_kinds > MAX_ENUMERATION_KINDS {
            return Ok((sources, false));
        }
        sources.try_reserve(1).map_err(|_| SnapshotError::Allocation)?;
        sources.push(EnumerationSource {
            service: ServiceId::parse(plan.service_name()).ok(),
            operation: OperationId::parse(plan.operation_name()).ok(),
            kinds: kinds.into_boxed_slice(),
            supported: ServiceId::is_valid(plan.service_name())
                && OperationId::is_valid(plan.operation_name())
                && plan.scope() == PlanScope::Region
                && plan.effective_emission(None) == Emission::EmitMetadata
                && plan.branches().iter().all(|branch| {
                    plan.effective_emission(Some(branch)) == Emission::EmitMetadata
                }),
        });
    }
    Ok((sources, true))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InventoryMembership {
    Present,
    Retired,
    Absent,
    Unobserved,
}

pub struct CompleteInventory<'a> {
    endpoints: Vec<Endpoint<'a>>,
    generation: [u8; 32],
    sweep: SweepSnapshot,
    enumerators: Vec<EnumerationSource>,
    enumeration_index_complete: bool,
    _evidence: EndpointEvidenceSet<'a>,
}
fn decode_inventory_sweep(
    directory: &SectionDirectory,
    file: &[u8],
) -> Result<SweepSnapshot, SnapshotError> {
    let bytes = directory
        .verify(SectionKind::Sweep, file)
        .map_err(|_| SnapshotError::Incomplete)?
        .bytes;
    SweepSnapshot::decode(bytes).map_err(|_| SnapshotError::Incomplete)
}

impl<'a> CompleteInventory<'a> {
    pub fn open(
        expected: &SnapshotIdentity<'_>,
        catalog: &RuntimeCatalog<'_>,
        file: &'a [u8],
        entries: &'a [EndpointEvidence<'a>],
    ) -> Result<Self, SnapshotError> {
        if expected.catalog_digest != catalog.source_digest() {
            return Err(SnapshotError::CatalogMismatch);
        }
        let snapshot = super::snap::open(expected, file).map_err(|_| SnapshotError::Incomplete)?;
        if snapshot.section(SectionKind::Records).is_none()
            || snapshot.section(SectionKind::Authority).is_none()
            || snapshot.section(SectionKind::Sweep).is_none()
        {
            return Err(SnapshotError::Incomplete);
        }
        let directory = SectionDirectory::from_file(file).map_err(|_| SnapshotError::Incomplete)?;
        let required = directory.required_bitmap();
        if required
            & (SectionKind::Records.bit() | SectionKind::Authority.bit() | SectionKind::Sweep.bit())
            != SectionKind::Records.bit() | SectionKind::Authority.bit() | SectionKind::Sweep.bit()
        {
            return Err(SnapshotError::Incomplete);
        }
        let evidence = EndpointEvidenceSet::new(entries, &directory, file)
            .map_err(|_| SnapshotError::Incomplete)?;
        let authority_bytes = directory
            .verify(SectionKind::Authority, file)
            .map_err(|_| SnapshotError::Incomplete)?
            .bytes;
        let authority = AuthoritySnapshot::decode(authority_bytes)
            .map_err(|_| SnapshotError::Incomplete)?;
        let sweep = decode_inventory_sweep(&directory, file)?;
        if sweep.identity().partition() != expected.partition {
            return Err(SnapshotError::Incomplete);
        }
        let (enumerators, enumeration_index_complete) = catalog_enumeration_sources(catalog)?;
        let mut resources = Vec::new();
        resources
            .try_reserve_exact(entries.len())
            .map_err(|_| SnapshotError::Allocation)?;
        for entry in entries {
            resources.push(
                entry
                    .endpoint()
                    .resource_key()
                    .map_err(|_| SnapshotError::Incomplete)?,
            );
        }
        if resources
            .windows(2)
            .any(|pair| matches!(pair, [left, right] if left >= right))
        {
            return Err(SnapshotError::Incomplete);
        }
        let mut sources = Vec::new();
        sources
            .try_reserve_exact(authority.retirement_members.len())
            .map_err(|_| SnapshotError::Allocation)?;
        for (ordinal, member) in authority.retirement_members.iter().enumerate() {
            let scope_index = usize::try_from(member.scope).map_err(|_| SnapshotError::Incomplete)?;
            let scope = authority
                .scopes
                .get(scope_index)
                .ok_or(SnapshotError::Incomplete)?;
            let resource = u32::try_from(ordinal).map_err(|_| SnapshotError::Incomplete)?;
            if member.resource != resource {
                return Err(SnapshotError::Incomplete);
            }
            sources.push((resource, scope.key));
        }
        if sources.len() != entries.len() {
            return Err(SnapshotError::Incomplete);
        }
        authority
            .validate_native(&resources, &sources)
            .map_err(|_| SnapshotError::Incomplete)?;
        let mut endpoints = Vec::new();
        endpoints
            .try_reserve_exact(entries.len())
            .map_err(|_| SnapshotError::Allocation)?;
        endpoints.extend(
            entries
                .iter()
                .enumerate()
                .filter_map(|(index, entry)| evidence.is_live(index).then_some(entry.endpoint())),
        );
        let generation: [u8; 32] = Sha256::digest(file).into();
        Ok(Self {
            endpoints,
            generation,
            sweep,
            enumerators,
            enumeration_index_complete,
            _evidence: evidence,
        })
    }

    pub fn live_observation(&self, key: &ResourceKey) -> Option<&'a Observation> {
        self._evidence.live_observation(key)
    }

    pub fn membership(&self, key: &ResourceKey) -> InventoryMembership {
        let endpoint = Endpoint::from_key(key);
        let Some((index, entry)) = self._evidence.census_entry(endpoint) else {
            return if self.has_complete_enumeration(&key.account, &key.region, &key.kind) {
                InventoryMembership::Absent
            } else {
                InventoryMembership::Unobserved
            };
        };
        if entry.endpoint() == endpoint && self._evidence.is_live(index) {
            InventoryMembership::Present
        } else if entry.endpoint() == endpoint {
            InventoryMembership::Retired
        } else {
            InventoryMembership::Absent
        }
    }

    pub fn generation(&self) -> [u8; 32] {
        self.generation
    }
    pub fn has_complete_enumeration(
        &self,
        account: &AccountId,
        region: &Region,
        kind: &Kind,
    ) -> bool {
        if !self.enumeration_index_complete
            || self.sweep.completion() != SweepCompletion::Complete
            || self.sweep.identity().mode() != SweepMode::Full
            || !self.sweep.identity().accounts().contains(account)
            || !self.sweep.identity().regions().contains(region)
        {
            return false;
        }
        let mut found_source = false;
        for source in self.enumerators.iter().filter(|source| {
            source.kinds.iter().any(|candidate| candidate == kind)
        }) {
            let (Some(service), Some(operation)) = (&source.service, &source.operation) else {
                return false;
            };
            if !self.sweep.identity().services().contains(service)
                || !self.sweep.identity().operations().contains(operation)
            {
                return false;
            }
            if !source.supported {
                return false;
            }
            let Some(coverage) = find_scope_coverage(
                &self.sweep,
                account,
                region,
                service,
                operation,
            ) else {
                return false;
            };
            found_source = true;
            if coverage.outcome() != ScopeOutcome::Complete {
                return false;
            }
        }
        found_source
    }

    pub fn sweep_finished_at(&self) -> EpochMillis {
        self.sweep.identity().finished_at()
    }
}

pub struct ReferenceIndex<'a> {
    results: Vec<ReferenceResult<'a>>,
    generation: Option<[u8; 32]>,
}

impl<'a> ReferenceIndex<'a> {
    pub fn new(references: &[Endpoint<'a>]) -> Result<Self, SnapshotError> {
        if references.len() > MAX_REFERENCES {
            return Err(SnapshotError::Bound);
        }
        let mut results = Vec::new();
        results
            .try_reserve_exact(references.len())
            .map_err(|_| SnapshotError::Allocation)?;
        results.extend(references.iter().copied().map(|reference| ReferenceResult {
            reference,
            resolution: Resolution::Pending,
        }));
        Ok(Self {
            results,
            generation: None,
        })
    }

    pub fn results(&self) -> &[ReferenceResult<'a>] {
        &self.results
    }

    pub fn is_bound_to(&self, inventory: &CompleteInventory<'_>) -> bool {
        self.generation == Some(inventory.generation)
    }


    pub fn pending_count(&self) -> usize {
        self.results
            .iter()
            .filter(|result| resolution_is_pending(&result.resolution))
            .count()
    }

    pub fn reset(&mut self) {
        for result in &mut self.results {
            result.resolution = Resolution::Pending;
        }
        self.generation = None;
    }

    pub fn replay(&mut self, inventory: &CompleteInventory<'_>) -> Result<(), SnapshotError> {
        if self
            .generation
            .is_some_and(|generation| generation != inventory.generation)
        {
            return Err(SnapshotError::GenerationMismatch);
        }
        self.replay_candidates(&inventory.endpoints)?;
        self.generation = Some(inventory.generation);
        Ok(())
    }

    fn validate_candidate_records(candidates: &[Endpoint<'_>]) -> Result<(), SnapshotError> {
        if candidates.windows(2).any(|pair| {
            matches!(pair, [left, right] if left >= right)
        }) {
            return Err(SnapshotError::Incomplete);
        }
        Ok(())
    }
    fn replay_candidates(
        &mut self,
        candidates: &[Endpoint<'_>],
    ) -> Result<(), SnapshotError> {
        if u32::try_from(candidates.len()).map_err(|_| SnapshotError::Bound)? > MAX_RESOURCE_COUNT {
            return Err(SnapshotError::Bound);
        }
        Self::validate_candidate_records(candidates)?;
        let pending = self.pending_count();
        if pending == 0 {
            return Ok(());
        }
        let mut counts = Vec::new();
        counts
            .try_reserve_exact(pending)
            .map_err(|_| SnapshotError::Allocation)?;
        for result in &self.results {
            if resolution_is_pending(&result.resolution) {
                counts.push((endpoint_identity(result.reference), 0_usize, None));
            }
        }
        counts.sort_unstable_by_key(|&(identity, _, _)| identity);
        counts.dedup_by_key(|entry| entry.0);
        for candidate in candidates {
            let candidate_identity = endpoint_identity(*candidate);
            if let Ok(index) = counts.binary_search_by(|(key, _, _)| {
                let ordering = key.cmp(&candidate_identity);
                if decision::identity_matches(*key, candidate_identity) {
                    std::cmp::Ordering::Equal
                } else {
                    ordering
                }
            }) && let Some((identity, count, matched)) = counts.get_mut(index)
            {
                *count = identity::matching_count(*identity, candidate_identity, *count)
                    .ok_or(SnapshotError::Bound)?;
                if *count == 1 {
                    *matched = Some(*candidate);
                } else {
                    *matched = None;
                }
            }
        }
        for result in &mut self.results {
            if !resolution_is_pending(&result.resolution) {
                continue;
            }
            let key = endpoint_identity(result.reference);
            let (count, candidate) = match counts.binary_search_by(|(indexed, _, _)| {
                let ordering = indexed.cmp(&key);
                if decision::identity_matches(*indexed, key) {
                    std::cmp::Ordering::Equal
                } else {
                    ordering
                }
            }) {
                Ok(index) => counts
                    .get(index)
                    .map_or((0, None), |(_, count, candidate)| (*count, *candidate)),
                Err(_) => (0, None),
            };
            publish_pending_resolution(&mut result.resolution, count, candidate)?;
        }
        Ok(())
    }
}

fn endpoint_identity(endpoint: Endpoint<'_>) -> identity::IdentityKey<'_> {
    let parsed =
        if (endpoint.kind() == "AWS::Lambda::Function"
            || endpoint.kind() == "aws:lambda:function")
            && endpoint.region() != "global"
        {
            crate::ops::lambda_exposure::lambda_function_identity_parts(
                endpoint.id(), endpoint.account(), endpoint.region(),
            )
            .map(|identity| (identity.name, identity.qualifier))
        } else {
            None
        };
    identity::candidate_identity_from_parts(
        endpoint.account(), endpoint.region(), endpoint.kind(), endpoint.id(), parsed,
    )
}

/// Replays pending references against the authoritative full resource census,
/// then requires the same complete snapshot boundary used by reference edges.
/// Replays only candidates opened through a complete, catalog-bound snapshot.
pub fn replay_verified_snapshot<'index, 'snapshot>(
    index: &mut ReferenceIndex<'index>,
    expected: &SnapshotIdentity<'_>,
    catalog: &RuntimeCatalog<'_>,
    file: &'snapshot [u8],
    entries: &'snapshot [EndpointEvidence<'snapshot>],
) -> Result<(), SnapshotError> {
    let inventory = CompleteInventory::open(expected, catalog, file, entries)?;
    index.replay(&inventory)
}
