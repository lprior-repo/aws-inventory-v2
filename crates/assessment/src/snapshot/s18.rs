#[cfg(flux)]
extern crate flux_core;

mod decision;
mod identity;
mod miss;

pub use miss::{MissScopeCompletion, MissScopeOutcome};

use super::base::SnapshotIdentity;
use super::s01::{SectionDirectory, SectionKind};
use super::s02::{SweepCompletion, SweepMode, SweepSnapshot};
use super::s05::{
    Endpoint, EndpointEvidence, EndpointEvidenceSet, ReferenceOutcome, ReferenceSection,
};
use super::s06::{AuthoritySnapshot, MAX_RESOURCE_COUNT};
use inventory_core::catalog::runtime::{
    Emission, KindClassificationPlan, PlanPurpose, PlanScope, RelationshipPlan, ResourceEmissions,
    RuntimeCatalog,
};
use inventory_core::inventory::page_charge;
use inventory_core::inventory::{
    AccountId, EpochMillis, Kind, Observation, OperationId, Region, ResourceKey, ScopeOutcome,
    ServiceId,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InventoryMembership {
    Present,
    Retired,
    Absent,
    Unobserved,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resolution {
    #[cfg_attr(flux, flux::variant(Resolution[0, 0]))]
    Pending,
    #[cfg_attr(flux, flux::variant(Resolution[1, 0]))]
    Unresolved,
    Resolved(ResourceKey),
    #[cfg_attr(flux, flux::variant((usize[@count]) -> Resolution[3, count]))]
    Ambiguous {
        matches: usize,
    },
}

impl Resolution {
    #[must_use]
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
    candidate: Option<&Endpoint<'_>>,
) -> Result<(), SnapshotError> {
    if !resolution_is_pending(resolution) {
        return Ok(());
    }
    *resolution = match decision::classify_resolution(true, candidate_count) {
        decision::ResolutionDecision::Pending => Resolution::Pending,
        decision::ResolutionDecision::Unresolved => Resolution::Unresolved,
        decision::ResolutionDecision::Resolved(_) => Resolution::Resolved(
            candidate
                .ok_or(SnapshotError::Incomplete)?
                .resource_key()
                .map_err(|_| SnapshotError::Incomplete)?,
        ),
        decision::ResolutionDecision::Ambiguous { matches } => Resolution::Ambiguous { matches },
    };
    Ok(())
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct ReferenceResult<'a> {
        reference: Endpoint<'a> => const_value,
        resolution: Resolution => const_borrow &Resolution,
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SnapshotError {
    #[error("snapshot reference queue exceeds its deterministic bound")]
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
    kinds
        .try_reserve(1)
        .map_err(|_| SnapshotError::Allocation)?;
    kinds.push(kind.clone());
    Ok(true)
}

fn validate_active_reference_liveness(
    references: &ReferenceSection<'_>,
    evidence: &EndpointEvidenceSet<'_>,
) -> Result<(), SnapshotError> {
    for outcome in references.entries() {
        validate_endpoint_liveness(&outcome.from(), evidence)?;
        validate_resolution_liveness(outcome.claimed_resolution(), evidence)?;
    }
    Ok(())
}

fn validate_resolution_liveness(
    resolution: &super::s05::Resolution<'_>,
    evidence: &EndpointEvidenceSet<'_>,
) -> Result<(), SnapshotError> {
    match resolution {
        super::s05::Resolution::Resolved(endpoint) => {
            validate_endpoint_liveness(endpoint, evidence)
        }
        super::s05::Resolution::Ambiguous(endpoints) => {
            for endpoint in endpoints.iter() {
                validate_endpoint_liveness(endpoint, evidence)?;
            }
            Ok(())
        }
        super::s05::Resolution::Unresolved => Ok(()),
    }
}

fn validate_endpoint_liveness(
    endpoint: &Endpoint<'_>,
    evidence: &EndpointEvidenceSet<'_>,
) -> Result<(), SnapshotError> {
    let key = endpoint
        .resource_key()
        .map_err(|_| SnapshotError::Incomplete)?;
    if evidence.resource_presence(&key) == ResourcePresence::Live {
        Ok(())
    } else {
        Err(SnapshotError::Incomplete)
    }
}
fn enumeration_complete(
    sweep: &SweepSnapshot,
    sources: &[EnumerationSource],
    index_complete: bool,
    &(account, region, kind): &(&AccountId, &Region, &Kind),
) -> bool {
    let identity = sweep.identity();
    if !index_complete
        || identity.completion() != SweepCompletion::Complete
        || identity.mode() != SweepMode::Full
        || !identity.accounts().contains(account)
        || !identity.regions().contains(region)
    {
        return false;
    }
    let mut found_source = false;
    for source in sources
        .iter()
        .filter(|source| source.kinds.iter().any(|candidate| candidate == kind))
    {
        let (Some(service), Some(operation)) = (&source.service, &source.operation) else {
            return false;
        };
        if !identity.services().contains(service)
            || !identity.operations().contains(operation)
            || !source.supported
        {
            return false;
        }
        let Some(coverage) = find_scope_coverage(sweep, account, region, service, operation) else {
            return false;
        };
        found_source = true;
        if coverage.outcome() != ScopeOutcome::Complete {
            return false;
        }
    }
    found_source
}

fn validate_active_reference_sweep(
    references: &ReferenceSection<'_>,
    sweep: &SweepSnapshot,
    sources: &[EnumerationSource],
    index_complete: bool,
) -> Result<(), SnapshotError> {
    if references.entries().is_empty() {
        return Ok(());
    }
    for outcome in references.entries() {
        validate_outcome_sweep(outcome, sweep, sources, index_complete)?;
    }
    Ok(())
}

fn validate_outcome_sweep(
    outcome: &ReferenceOutcome<'_>,
    sweep: &SweepSnapshot,
    sources: &[EnumerationSource],
    index_complete: bool,
) -> Result<(), SnapshotError> {
    let account =
        AccountId::parse(outcome.target().account()).map_err(|_| SnapshotError::Incomplete)?;
    let region = Region::parse(outcome.target().region()).map_err(|_| SnapshotError::Incomplete)?;
    for name in outcome.target().candidate_kinds() {
        let kind = Kind::parse(name).map_err(|_| SnapshotError::Incomplete)?;
        if !enumeration_complete(sweep, sources, index_complete, &(&account, &region, &kind)) {
            return Err(SnapshotError::Incomplete);
        }
    }
    Ok(())
}

fn inventory_resource_keys(
    entries: &[EndpointEvidence<'_>],
) -> Result<Vec<ResourceKey>, SnapshotError> {
    let count = u32::try_from(entries.len()).map_err(|_| SnapshotError::Bound)?;
    if count > MAX_RESOURCE_COUNT {
        return Err(SnapshotError::Bound);
    }
    let mut resources = crate::try_vec_exact(entries.len(), SnapshotError::Allocation)?;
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
    Ok(resources)
}

fn validate_native_authority(
    authority: &AuthoritySnapshot<'_>,
    resources: &[ResourceKey],
) -> Result<(), SnapshotError> {
    let mut sources = crate::try_vec_exact(
        authority.retirement_members.len(),
        SnapshotError::Allocation,
    )?;
    for (ordinal, member) in authority.retirement_members.iter().enumerate() {
        let scope = authority
            .scopes
            .get(usize::try_from(member.scope).map_err(|_| SnapshotError::Incomplete)?)
            .ok_or(SnapshotError::Incomplete)?;
        let resource = u32::try_from(ordinal).map_err(|_| SnapshotError::Incomplete)?;
        if member.resource != resource {
            return Err(SnapshotError::Incomplete);
        }
        sources.push((resource, scope.key));
    }
    if sources.len() != resources.len() {
        return Err(SnapshotError::Incomplete);
    }
    authority
        .validate_native(resources, &sources)
        .map_err(|_| SnapshotError::Incomplete)
}

fn find_scope_coverage<'a>(
    sweep: &'a SweepSnapshot,
    account: &AccountId,
    region: &Region,
    service: &ServiceId,
    operation: &OperationId,
) -> Option<&'a super::s02::ScopeCoverage> {
    let index = sweep
        .coverage()
        .binary_search_by(|coverage| {
            (
                coverage.account(),
                coverage.region(),
                coverage.service(),
                coverage.operation(),
            )
                .cmp(&(account, region, service, operation))
        })
        .ok()?;
    sweep.coverage().get(index)
}

fn collect_enumeration_kinds(
    kinds: &mut Vec<Kind>,
    emissions: &ResourceEmissions,
) -> Result<bool, SnapshotError> {
    for emission in emissions.iter() {
        if !insert_enumeration_kind(kinds, emission.kind())? {
            return Ok(false);
        }
        if !insert_classification_kinds(kinds, emission.classification())? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn insert_classification_kinds(
    kinds: &mut Vec<Kind>,
    classification: Option<&KindClassificationPlan>,
) -> Result<bool, SnapshotError> {
    let Some(classification) = classification else {
        return Ok(true);
    };
    for (_, kind) in classification.variants.iter() {
        if !insert_enumeration_kind(kinds, kind)? {
            return Ok(false);
        }
    }
    Ok(true)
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
        let mut kinds = Vec::<Kind>::new();
        if !collect_enumeration_kinds(&mut kinds, plan.resource_emissions())? {
            return Ok((sources, false));
        }
        total_kinds = total_kinds
            .checked_add(kinds.len())
            .ok_or(SnapshotError::Bound)?;
        if total_kinds > MAX_ENUMERATION_KINDS {
            return Ok((sources, false));
        }
        sources
            .try_reserve(1)
            .map_err(|_| SnapshotError::Allocation)?;
        sources.push(EnumerationSource {
            service: ServiceId::parse(plan.service_name()).ok(),
            operation: OperationId::parse(plan.operation_name()).ok(),
            kinds: kinds.into_boxed_slice(),
            supported: ServiceId::is_valid(plan.service_name())
                && OperationId::is_valid(plan.operation_name())
                && plan.scope() == PlanScope::Region
                && plan.effective_emission(None) == Emission::EmitMetadata
                && plan
                    .branches()
                    .iter()
                    .all(|branch| plan.effective_emission(Some(branch)) == Emission::EmitMetadata),
        });
    }
    Ok((sources, true))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ResourcePresence {
    Live,
    Retired,
    NotObserved,
}

pub struct CompleteInventory<'a> {
    live_resource_keys: Vec<ResourceKey>,
    generation: [u8; 32],
    sweep: SweepSnapshot,
    enumerators: Vec<EnumerationSource>,
    enumeration_index_complete: bool,
    active_references: ReferenceSection<'a>,
    catalog_digest: [u8; 32],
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

fn complete_directory(file: &[u8]) -> Result<SectionDirectory, SnapshotError> {
    let directory = SectionDirectory::from_file(file).map_err(|_| SnapshotError::Incomplete)?;
    let required = directory.required_bitmap();
    if required
        & (SectionKind::Records.bit() | SectionKind::Authority.bit() | SectionKind::Sweep.bit())
        != SectionKind::Records.bit() | SectionKind::Authority.bit() | SectionKind::Sweep.bit()
    {
        return Err(SnapshotError::Incomplete);
    }
    Ok(directory)
}

fn evidence_error(error: super::s05::CodecError) -> SnapshotError {
    match error {
        super::s05::CodecError::Bound => SnapshotError::Bound,
        super::s05::CodecError::Endpoint
        | super::s05::CodecError::Target
        | super::s05::CodecError::Relation
        | super::s05::CodecError::Evidence
        | super::s05::CodecError::Resolution
        | super::s05::CodecError::Provenance
        | super::s05::CodecError::Version
        | super::s05::CodecError::Malformed
        | super::s05::CodecError::Trailing
        | super::s05::CodecError::Encode => SnapshotError::Incomplete,
    }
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
        let directory = complete_directory(file)?;
        let evidence = EndpointEvidenceSet::new_for_complete_snapshot(entries, &directory, file)
            .map_err(evidence_error)?;
        let active_references =
            ReferenceSection::decode_from_snapshot_with_evidence(&directory, file, &evidence)
                .map_err(|_| SnapshotError::Incomplete)?;
        validate_active_reference_liveness(&active_references, &evidence)?;
        let authority = evidence
            .native_authority()
            .ok_or(SnapshotError::Incomplete)?;
        let mut resources = inventory_resource_keys(entries)?;
        validate_native_authority(authority, &resources)?;
        let sweep = decode_inventory_sweep(&directory, file)?;
        if sweep.identity().partition() != expected.partition {
            return Err(SnapshotError::Incomplete);
        }
        let (enumerators, enumeration_index_complete) = catalog_enumeration_sources(catalog)?;
        validate_active_reference_sweep(
            &active_references,
            &sweep,
            &enumerators,
            enumeration_index_complete,
        )?;
        let generation = snapshot.generation();
        resources.retain(|key| evidence.live_observation(key).is_some());
        let live_resource_keys = resources;
        if sweep.identity().finished_at().value() != snapshot.finished_at_ms() {
            return Err(SnapshotError::Incomplete);
        }
        Ok(Self {
            live_resource_keys,
            generation,
            sweep,
            enumerators,
            enumeration_index_complete,
            active_references,
            catalog_digest: *snapshot.identity().catalog_digest,
            _evidence: evidence,
        })
    }

    pub fn catalog_matches(&self, catalog: &RuntimeCatalog<'_>) -> bool {
        self.catalog_digest == *catalog.source_digest()
    }

    #[must_use]
    pub fn generation(&self) -> [u8; 32] {
        self.generation
    }

    #[must_use]
    pub fn same_live_resources(&self, resources: &[&ResourceKey]) -> bool {
        resources.len() == self.live_resource_keys.len()
            && resources
                .iter()
                .zip(&self.live_resource_keys)
                .all(|(provided, live)| *provided == live)
    }

    #[must_use]
    pub fn sweep_finished_at(&self) -> EpochMillis {
        self.sweep.identity().finished_at()
    }

    #[must_use]
    pub fn live_observation(&self, key: &ResourceKey) -> Option<&'a Observation> {
        self._evidence.live_observation(key)
    }

    pub fn live_observations<'inventory>(
        &'inventory self,
    ) -> impl Iterator<Item = &'a Observation> + Clone + 'inventory
    where
        'a: 'inventory,
    {
        self._evidence.live_observations()
    }

    #[must_use]
    pub fn live_resource_keys(&self) -> &[ResourceKey] {
        &self.live_resource_keys
    }

    pub fn active_reference_section(&self) -> Result<&ReferenceSection<'a>, SnapshotError> {
        Ok(&self.active_references)
    }

    pub(crate) fn verified_sweep(&self) -> &SweepSnapshot {
        &self.sweep
    }

    pub(crate) fn endpoint_evidence(&self) -> &EndpointEvidenceSet<'a> {
        &self._evidence
    }

    #[must_use]
    pub fn membership(&self, key: &ResourceKey) -> InventoryMembership {
        let endpoint = Endpoint::from_key(key);
        let Some((index, entry)) = self._evidence.census_entry(&endpoint) else {
            return self.unobserved_membership(key);
        };
        if entry.endpoint() == endpoint && self._evidence.is_live(index) {
            return InventoryMembership::Present;
        }
        if entry.endpoint() == endpoint {
            return InventoryMembership::Retired;
        }
        self.unobserved_membership(key)
    }

    fn unobserved_membership(&self, key: &ResourceKey) -> InventoryMembership {
        if self.has_complete_enumeration(&key.account, &key.region, &key.kind) {
            InventoryMembership::Absent
        } else {
            InventoryMembership::Unobserved
        }
    }

    fn observe_completed_miss(
        &self,
        tracker: &mut super::s19::MissTracker,
        identity: &super::s02::SweepIdentity,
        sweep_id: &str,
        sequence: u64,
        coverage: &super::s02::ScopeCoverage,
        scope: &super::s06::Scope,
    ) -> Result<super::s19::MissTransition, super::s19::MissError> {
        use super::s02::SweepCompletion;
        use super::s06::RecordOutcome;
        use super::s19::{CompletedSweepEvidence, MissError, MissTransition, ResourceObservation};

        if !identity.accounts().contains(tracker.scope().account())
            || !identity.regions().contains(tracker.scope().region())
            || !identity.services().contains(tracker.scope().service())
            || !identity.operations().contains(tracker.scope().operation())
        {
            return Ok(MissTransition::Ignored);
        }
        let Some(outcome) = scope.sweeps.iter().find(|sweep| sweep.sweep_id == sweep_id)
        else {
            return Ok(MissTransition::Ignored);
        };
        if outcome.sequence != sequence {
            return Ok(MissTransition::Ignored);
        }
        if coverage.outcome() != super::s02::ScopeOutcome::Complete
            || identity.completion() != SweepCompletion::Complete
            || identity.mode() != super::s02::SweepMode::Full
        {
            return Ok(MissTransition::Ignored);
        }
        let resource = tracker.resource();
        let scope_enumerates_resource = tracker.scope().parent().is_none()
            && tracker.scope().branch().is_none()
            && tracker.scope().context().is_none()
            && self.enumerators.iter().any(|source| {
                source.supported
                    && source.kinds.iter().any(|kind| kind == &resource.kind)
                    && source.service.as_ref() == Some(tracker.scope().service())
                    && source.operation.as_ref() == Some(tracker.scope().operation())
            });
        if !scope_enumerates_resource
            || !self.has_complete_enumeration(&resource.account, &resource.region, &resource.kind)
        {
            return Ok(MissTransition::Ignored);
        }
        if outcome.outcome != RecordOutcome::Complete
            || !outcome.authority_complete
            || outcome.selected_prefixes.is_empty()
            || outcome.generation == 0
            || outcome.generation != outcome.authority_generation
        {
            return Ok(MissTransition::Ignored);
        }
        let mut selected_prefixes =
            crate::try_vec_exact(outcome.selected_prefixes.len(), MissError::Allocation)?;
        for prefix in &outcome.selected_prefixes {
            let mut owned_prefix = String::new();
            owned_prefix
                .try_reserve_exact(prefix.len())
                .map_err(|_| MissError::Allocation)?;
            owned_prefix.push_str(prefix);
            selected_prefixes.push(owned_prefix);
        }
        let Ok(comparable_authority) = super::s19::ComparableAuthority::new(
            tracker.scope().clone(),
            selected_prefixes,
            outcome.generation,
            outcome.authority_generation,
        ) else {
            return Ok(MissTransition::Ignored);
        };
        let observation = match self.membership(tracker.resource()) {
            InventoryMembership::Present => ResourceObservation::Present,
            InventoryMembership::Retired | InventoryMembership::Absent => {
                ResourceObservation::Missing
            }
            InventoryMembership::Unobserved => return Ok(MissTransition::Ignored),
        };
        tracker.observe(CompletedSweepEvidence::Authoritative {
            sweep_id,
            sequence,
            authority: &comparable_authority,
            observation,
        })
    }

    pub fn observe_miss_tracker(
        &self,
        tracker: &mut super::s19::MissTracker,
        scope_outcome: MissScopeOutcome<'_>,
    ) -> Result<super::s19::MissTransition, super::s19::MissError> {
        use super::s02::SweepCompletion;
        use super::s06::RecordOutcome;
        use super::s19::{
            ComparableAuthority, CompletedSweepEvidence, MissError, MissTransition,
            ResourceObservation,
        };

        let Some(authority) = self._evidence.native_authority() else {
            return Ok(MissTransition::Ignored);
        };
        let Some(scope) = authority
            .scopes
            .iter()
            .find(|scope| page_charge::matches_encoded_scope(tracker.scope(), scope.key))
        else {
            return Ok(MissTransition::Ignored);
        };
        let identity = self.sweep.identity();
        let sweep_id = scope_outcome.sweep_id;
        let sequence = scope_outcome.sequence;
        if identity.sweep_id().as_str() != sweep_id || sequence == 0 {
            return Ok(MissTransition::Ignored);
        }
        let Some(coverage) = find_scope_coverage(
            &self.sweep,
            tracker.scope().account(),
            tracker.scope().region(),
            tracker.scope().service(),
            tracker.scope().operation(),
        ) else {
            return Ok(MissTransition::Ignored);
        };
        match scope_outcome.completion {
            MissScopeCompletion::Failed => {
                if identity.completion() != SweepCompletion::Incomplete {
                    return Ok(MissTransition::Ignored);
                }
                if coverage.outcome() != ScopeOutcome::Failed
                    || scope.sweeps.iter().any(|sweep| sweep.sweep_id == sweep_id)
                    || scope.sweeps.iter().any(|sweep| sweep.sequence >= sequence)
                {
                    return Ok(MissTransition::Ignored);
                }
                Ok(MissTransition::Ignored)
            }
            MissScopeCompletion::Completed => {
                return self.observe_completed_miss(
                    tracker,
                    identity,
                    sweep_id,
                    sequence,
                    coverage,
                    scope,
                );
            }
        }
    }

    pub fn has_complete_trigger_enumeration(
        &self,
        catalog: &RuntimeCatalog<'_>,
        target: &ResourceKey,
    ) -> bool {
        if !self.catalog_matches(catalog) || !self.enumeration_index_complete {
            return false;
        }
        let identity = self.sweep.identity();
        if identity.completion() != SweepCompletion::Complete
            || identity.mode() != SweepMode::Full
            || !identity.accounts().contains(&target.account)
            || !identity.regions().contains(&target.region)
        {
            return false;
        }
        self.has_complete_trigger_relation_enumeration(catalog, target)
    }

    fn has_complete_trigger_relation_enumeration(
        &self,
        catalog: &RuntimeCatalog<'_>,
        target: &ResourceKey,
    ) -> bool {
        let mut found_relation = false;
        for relation in catalog.relationships().iter().filter(|relation| {
            relation.relation.as_str() == "TRIGGERS"
                && relation
                    .target_kinds
                    .iter()
                    .any(|kind| kind == &target.kind)
        }) {
            found_relation = true;
            if !self.trigger_relation_enumerated(catalog, target, relation) {
                return false;
            }
        }
        found_relation
    }

    fn trigger_relation_enumerated(
        &self,
        catalog: &RuntimeCatalog<'_>,
        target: &ResourceKey,
        relation: &RelationshipPlan,
    ) -> bool {
        let mut found_enumerator = false;
        for source in self.enumerators.iter().filter(|source| {
            source
                .kinds
                .iter()
                .any(|kind| kind == &relation.source_kind)
        }) {
            found_enumerator = true;
            if !self.trigger_source_complete(catalog, target, source) {
                return false;
            }
        }
        found_enumerator
    }

    fn trigger_source_complete(
        &self,
        catalog: &RuntimeCatalog<'_>,
        target: &ResourceKey,
        source: &EnumerationSource,
    ) -> bool {
        let identity = self.sweep.identity();
        let (Some(service), Some(operation)) = (&source.service, &source.operation) else {
            return false;
        };
        let regional_plan_exists = catalog.plans().iter().any(|plan| {
            plan.service_name() == service.as_str()
                && plan.operation_name() == operation.as_str()
                && plan.scope() == PlanScope::Region
        });
        if !source.supported
            || !regional_plan_exists
            || !identity.services().contains(service)
            || !identity.operations().contains(operation)
        {
            return false;
        }
        find_scope_coverage(
            &self.sweep,
            &target.account,
            &target.region,
            service,
            operation,
        )
        .is_some_and(|scope| scope.outcome() == ScopeOutcome::Complete)
    }

    #[must_use]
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
        for source in self
            .enumerators
            .iter()
            .filter(|source| source.kinds.iter().any(|candidate| candidate == kind))
        {
            let (Some(service), Some(operation)) = (&source.service, &source.operation) else {
                return false;
            };
            if !self.sweep.identity().services().contains(service)
                || !self.sweep.identity().operations().contains(operation)
                || !source.supported
            {
                return false;
            }
            let Some(coverage) =
                find_scope_coverage(&self.sweep, account, region, service, operation)
            else {
                return false;
            };
            found_source = true;
            if coverage.outcome() != ScopeOutcome::Complete {
                return false;
            }
        }
        found_source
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
        let mut results = crate::try_vec_exact(references.len(), SnapshotError::Allocation)?;
        results.extend(references.iter().copied().map(|reference| ReferenceResult {
            reference,
            resolution: Resolution::Pending,
        }));
        Ok(Self {
            results,
            generation: None,
        })
    }

    #[must_use]
    pub fn results(&self) -> &[ReferenceResult<'a>] {
        &self.results
    }

    #[must_use]
    pub fn is_bound_to(&self, inventory: &CompleteInventory<'_>) -> bool {
        self.generation == Some(inventory.generation)
    }

    #[must_use]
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
        self.replay_candidates(&inventory.live_resource_keys)?;
        self.generation = Some(inventory.generation);
        Ok(())
    }

    fn validate_candidate_records(candidates: &[ResourceKey]) -> Result<(), SnapshotError> {
        if candidates
            .windows(2)
            .any(|pair| matches!(pair, [left, right] if left >= right))
        {
            return Err(SnapshotError::Incomplete);
        }
        Ok(())
    }

    fn replay_candidates(&mut self, candidates: &[ResourceKey]) -> Result<(), SnapshotError> {
        if u32::try_from(candidates.len()).map_err(|_| SnapshotError::Bound)? > MAX_RESOURCE_COUNT {
            return Err(SnapshotError::Bound);
        }
        Self::validate_candidate_records(candidates)?;
        let pending = self.pending_count();
        if pending == 0 {
            return Ok(());
        }
        let mut counts = crate::try_vec_exact(pending, SnapshotError::Allocation)?;
        for result in &self.results {
            if resolution_is_pending(&result.resolution) {
                counts.push((endpoint_identity(&result.reference), 0_usize, None));
            }
        }
        counts.sort_unstable_by_key(|&(identity, _, _)| identity);
        counts.dedup_by_key(|entry| entry.0);
        for candidate in candidates {
            let endpoint = Endpoint::from_key(candidate);
            let candidate_identity = endpoint_identity(&endpoint);
            let Ok(index) =
                counts.binary_search_by(|(key, _, _)| compare_identities(key, &candidate_identity))
            else {
                continue;
            };
            let Some((identity, count, matched)) = counts.get_mut(index) else {
                continue;
            };
            *count = identity::matching_count(identity, &candidate_identity, *count)
                .ok_or(SnapshotError::Bound)?;
            *matched = (*count == 1).then_some(endpoint);
        }
        for result in &mut self.results {
            if !resolution_is_pending(&result.resolution) {
                continue;
            }
            let key = endpoint_identity(&result.reference);
            let (count, candidate) = match counts
                .binary_search_by(|(indexed, _, _)| compare_identities(indexed, &key))
            {
                Ok(index) => counts
                    .get(index)
                    .map_or((0, None), |(_, count, candidate)| (*count, *candidate)),
                Err(_) => (0, None),
            };
            publish_pending_resolution(&mut result.resolution, count, candidate.as_ref())?;
        }
        Ok(())
    }
}

fn compare_identities<'a>(
    left: &identity::IdentityKey<'a>,
    right: &identity::IdentityKey<'a>,
) -> std::cmp::Ordering {
    if decision::identity_matches(left, right) {
        std::cmp::Ordering::Equal
    } else {
        left.cmp(right)
    }
}

fn endpoint_identity<'a>(endpoint: &Endpoint<'a>) -> identity::IdentityKey<'a> {
    let parsed = if (endpoint.kind() == "AWS::Lambda::Function"
        || endpoint.kind() == "aws:lambda:function")
        && endpoint.region() != "global"
    {
        crate::ops::lambda_exposure::lambda_function_identity_parts(
            endpoint.id(),
            endpoint.account(),
            endpoint.region(),
        )
        .map(|identity| (identity.name, identity.qualifier))
    } else {
        None
    };
    identity::candidate_identity_from_parts(
        endpoint.account(),
        endpoint.region(),
        endpoint.kind(),
        endpoint.id(),
        &parsed,
    )
}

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
