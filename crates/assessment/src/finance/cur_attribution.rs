use crate::evidence::edge::{ReferenceState, ScopeState};
use crate::finance::bill::{
    BillCalculationStatus, BillContribution, BillEvidenceQualification, BillKey,
    BillReconciliation, BillSourceEvidence, BillTotal,
};
use crate::finance::cur2_adapter::Cur2Line;
use crate::finance::resource_identity::{CurResourceIdentity, UnmatchedReason, normalize_cur_line};
use crate::maps::graph::{
    CanonicalGraph, GraphError, NeighborhoodAssessmentIndex, SnapshotCoverage,
};
use crate::prices::p01::Money;
use crate::snapshot::s05::Endpoint;
use crate::snapshot::s18::{CompleteInventory, InventoryMembership};
use crate::snapshot::snap::Snapshot;
use inventory_core::catalog::runtime::{
    Emission, PlanPurpose, ResourceEmissionPlan, RuntimeCatalog,
};

use inventory_core::inventory::{EpochMillis, Kind, ResourceKey};
use std::collections::HashMap;
use thiserror::Error;

mod decision;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attribution<'data> {
    Matched(&'data ResourceKey),
    Unresolved(UnresolvedReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnresolvedReason {
    Identity(UnmatchedReason),
    ServiceMappingMissing,
    ServiceMappingConflict,
    UnsupportedCatalogPlan,
    NoResourceMatch,
    AmbiguousResourceMatch,
    AmbiguousRelationship,
    IncompleteNeighborhood,
    IncompleteReferenceEvidence,
    IncompleteScopeEvidence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttributedContribution<'bill, 'line, 'data> {
    contribution: &'bill BillContribution<'bill, 'line>,
    attribution: Attribution<'data>,
}

impl<'bill, 'line, 'data> AttributedContribution<'bill, 'line, 'data> {
    pub const fn contribution(&self) -> &'bill BillContribution<'bill, 'line> {
        self.contribution
    }

    pub const fn attribution(&self) -> &Attribution<'data> {
        &self.attribution
    }

    pub fn key(&self) -> BillKey<'line> {
        self.contribution.key()
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.contribution.amount(),))]
    pub const fn amount(&self) -> Money {
        self.contribution.amount()
    }

    pub const fn source_line(&self) -> Cur2Line<'line> {
        self.contribution.source_line()
    }

    pub const fn source_row_number(&self) -> usize {
        self.contribution.source_line().row_number()
    }

    pub const fn source_file_index(&self) -> usize {
        self.contribution.source_file_index()
    }

    pub const fn source_line_index(&self) -> usize {
        self.contribution.source_line_index()
    }
}

#[derive(Debug)]
pub struct AttributionReport<'bill, 'line, 'data> {
    source_bill: &'bill BillReconciliation<'bill, 'line>,
    contributions: Vec<AttributedContribution<'bill, 'line, 'data>>,
    matched_count: usize,
    unresolved_count: usize,
    graph_coverage: SnapshotCoverage,
    inventory_generation: Option<[u8; 32]>,
}

impl<'bill, 'line, 'data> AttributionReport<'bill, 'line, 'data> {
    pub fn source_bill(&self) -> &'bill BillReconciliation<'bill, 'line> {
        self.source_bill
    }

    pub fn contributions(&self) -> &[AttributedContribution<'bill, 'line, 'data>] {
        &self.contributions
    }

    pub fn totals(&self) -> &[BillTotal<'line>] {
        self.source_bill.totals()
    }

    pub fn line_count(&self) -> usize {
        self.contributions.len()
    }

    pub const fn matched_count(&self) -> usize {
        self.matched_count
    }

    pub const fn unresolved_count(&self) -> usize {
        self.unresolved_count
    }

    pub fn is_complete_attribution(&self) -> bool {
        !self.contributions.is_empty() && self.unresolved_count == 0
    }

    pub const fn source_status(&self) -> BillCalculationStatus {
        self.source_bill.status()
    }

    pub const fn source_qualification(&self) -> BillEvidenceQualification {
        self.source_bill.evidence_qualification()
    }

    pub fn source_evidence(&self) -> &[BillSourceEvidence] {
        self.source_bill.source_evidence()
    }

    pub const fn graph_coverage(&self) -> SnapshotCoverage {
        self.graph_coverage
    }

    pub const fn inventory_generation(&self) -> Option<[u8; 32]> {
        self.inventory_generation
    }

    pub const fn is_provisional(&self) -> bool {
        true
    }
}

#[derive(Debug, Error)]
pub enum AttributionError {
    #[error("could not reserve attribution rows")]
    AllocationFailure,
    #[error(transparent)]
    Graph(#[from] GraphError),
    #[error("catalog does not establish a unique mapping for the CUR service")]
    ServiceMapping(UnresolvedReason),
    #[error("catalog resource candidate count {actual} exceeds limit {limit}")]
    CandidateLimitExceeded { actual: usize, limit: usize },
    #[error("runtime catalog does not match the snapshot inventory")]
    CatalogMismatch,
    #[error("graph or inventory is not bound to the same opened snapshot")]
    InventorySnapshotMismatch,
    #[error("graph and neighborhood index are not bound to the same graph")]
    GraphIndexMismatch,
}

pub fn attribute_reconciliation_with_inventory<'bill, 'line, 'data, 'scope>(
    bill: &'bill BillReconciliation<'bill, 'line>,
    catalog: &RuntimeCatalog<'_>,
    graph: &CanonicalGraph<'data>,
    index: &NeighborhoodAssessmentIndex<'_, 'data, 'scope>,
    snapshot: &Snapshot<'_>,
    inventory: &'bill CompleteInventory<'_>,
    freshness: InventoryFreshness,
) -> Result<AttributionReport<'bill, 'line, 'data>, AttributionError> {
    if !index.is_bound_to_graph(graph) {
        return Err(AttributionError::GraphIndexMismatch);
    }
    if snapshot.identity().catalog_digest != catalog.source_digest()
        || !inventory.catalog_matches(catalog)
    {
        return Err(AttributionError::CatalogMismatch);
    }
    if inventory.generation() != snapshot.generation()
        || !inventory.same_live_resources(graph.nodes())
        || inventory.sweep_finished_at().value() > freshness.report_as_of.value()
    {
        return Err(AttributionError::InventorySnapshotMismatch);
    }
    let service_kinds = CatalogServiceKindIndex::from_catalog(catalog)?;
    attribute_with_index(
        bill,
        graph,
        index,
        Some(inventory),
        Some(freshness),
        &service_kinds,
    )
}

pub fn attribute_reconciliation<'bill, 'line, 'data, 'scope>(
    bill: &'bill BillReconciliation<'bill, 'line>,
    catalog: &RuntimeCatalog<'_>,
    graph: &CanonicalGraph<'data>,
    index: &NeighborhoodAssessmentIndex<'_, 'data, 'scope>,
) -> Result<AttributionReport<'bill, 'line, 'data>, AttributionError> {
    if !index.is_bound_to_graph(graph) {
        return Err(AttributionError::GraphIndexMismatch);
    }
    let service_kinds = CatalogServiceKindIndex::from_catalog(catalog)?;
    attribute_with_index(bill, graph, index, None, None, &service_kinds)
}

fn attribute_with_index<'bill, 'line, 'data, 'scope>(
    bill: &'bill BillReconciliation<'bill, 'line>,
    graph: &CanonicalGraph<'data>,
    index: &NeighborhoodAssessmentIndex<'_, 'data, 'scope>,
    inventory: Option<&CompleteInventory<'_>>,
    freshness: Option<InventoryFreshness>,
    service_kinds: &CatalogServiceKindIndex<'_>,
) -> Result<AttributionReport<'bill, 'line, 'data>, AttributionError> {
    let mut contributions = Vec::new();
    contributions
        .try_reserve_exact(bill.contributions().len())
        .map_err(|_| AttributionError::AllocationFailure)?;
    let mut matched_count = 0usize;
    for contribution in bill.contributions() {
        let attribution = attribute_one(
            contribution,
            service_kinds,
            graph,
            index,
            inventory,
            freshness,
        )?;
        if matches!(attribution, Attribution::Matched(_)) {
            matched_count = matched_count.saturating_add(1);
        }
        contributions.push(AttributedContribution {
            contribution,
            attribution,
        });
    }
    let unresolved_count = contributions.len().saturating_sub(matched_count);
    Ok(AttributionReport {
        source_bill: bill,
        contributions,
        matched_count,
        unresolved_count,
        graph_coverage: graph.coverage(),
        inventory_generation: inventory.map(CompleteInventory::generation),
    })
}

fn attribute_one<'data, 'scope>(
    contribution: &BillContribution<'_, '_>,
    service_kinds: &CatalogServiceKindIndex<'_>,
    graph: &CanonicalGraph<'data>,
    index: &NeighborhoodAssessmentIndex<'_, 'data, 'scope>,
    inventory: Option<&CompleteInventory<'_>>,
    freshness: Option<InventoryFreshness>,
) -> Result<Attribution<'data>, AttributionError> {
    let identity = normalize_cur_line(contribution.source_line().normalized());
    let key = match identity {
        CurResourceIdentity::Matched(key) => key,
        CurResourceIdentity::Unmatched(reason) => {
            return Ok(Attribution::Unresolved(UnresolvedReason::Identity(reason)));
        }
    };
    if graph.coverage() != SnapshotCoverage::Complete {
        return Ok(Attribution::Unresolved(
            UnresolvedReason::IncompleteNeighborhood,
        ));
    }
    let attribution = resolve_unique_node(&key, service_kinds, graph, index)?;
    let Attribution::Unresolved(UnresolvedReason::NoResourceMatch) = attribution else {
        return Ok(attribution);
    };
    let (Some(inventory), Some(freshness)) = (inventory, freshness) else {
        return Ok(Attribution::Unresolved(
            UnresolvedReason::IncompleteNeighborhood,
        ));
    };
    if inventory_proves_complete_absence(inventory, &key, service_kinds, contribution, freshness)? {
        return Ok(Attribution::Unresolved(UnresolvedReason::NoResourceMatch));
    }
    Ok(Attribution::Unresolved(
        UnresolvedReason::IncompleteNeighborhood,
    ))
}

fn inventory_proves_complete_absence(
    inventory: &CompleteInventory<'_>,
    identity: &crate::finance::resource_identity::CurResourceKey,
    service_kinds: &CatalogServiceKindIndex<'_>,
    contribution: &BillContribution<'_, '_>,
    freshness: InventoryFreshness,
) -> Result<bool, AttributionError> {
    let inventory_current =
        inventory_scope_is_current(inventory.sweep_finished_at(), contribution, freshness);
    if !inventory_current {
        return Ok(false);
    }
    let Ok(mapping) = service_kinds.mapping_for(identity) else {
        return Ok(false);
    };
    if !decision::candidate_scan_is_bounded(mapping.kinds.len(), MAX_CANDIDATE_RESOURCE_KINDS) {
        return Err(AttributionError::CandidateLimitExceeded {
            actual: mapping.kinds.len(),
            limit: MAX_CANDIDATE_RESOURCE_KINDS,
        });
    }
    let all_candidates_absent = mapping.kinds.iter().all(|kind| {
        let enumeration_complete =
            inventory.has_complete_enumeration(identity.account(), identity.region(), kind);
        if !enumeration_complete {
            return false;
        }
        let candidate = ResourceKey {
            account: identity.account().clone(),
            region: identity.region().clone(),
            kind: (*kind).clone(),
            id: identity.resource_id().clone(),
        };
        decision::catalog_candidate_proves_absence(
            enumeration_complete,
            inventory.membership(&candidate) == InventoryMembership::Absent,
        )
    });
    Ok(decision::inventory_proves_complete_absence(
        inventory_current,
        mapping.kinds.len(),
        MAX_CANDIDATE_RESOURCE_KINDS,
        all_candidates_absent,
    ))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InventoryFreshness {
    report_as_of: EpochMillis,
    max_age_ms: u64,
}

impl InventoryFreshness {
    pub const fn new(report_as_of: EpochMillis, max_age_ms: u64) -> Self {
        Self {
            report_as_of,
            max_age_ms,
        }
    }

    pub const fn report_as_of(&self) -> EpochMillis {
        self.report_as_of
    }

    pub const fn max_age_ms(&self) -> u64 {
        self.max_age_ms
    }

    fn max_age_within_epoch_range(&self) -> i64 {
        i64::try_from(self.max_age_ms).unwrap_or(i64::MAX)
    }
}

fn inventory_scope_is_current(
    finished_at: EpochMillis,
    contribution: &BillContribution<'_, '_>,
    freshness: InventoryFreshness,
) -> bool {
    let Ok(usage_end) =
        crate::ops::instant::parse_utc(contribution.source_line().usage_interval().end())
    else {
        return false;
    };
    decision::inventory_is_current_for_usage(
        finished_at.value(),
        usage_end.value(),
        freshness.report_as_of.value(),
        freshness.max_age_within_epoch_range(),
    )
}

struct ServiceKindMapping<'catalog> {
    service_name: &'catalog str,
    conflicting: bool,
    kinds: Vec<&'catalog Kind>,
}

const MAX_CANDIDATE_RESOURCE_KINDS: usize = 256;

pub(crate) struct CatalogServiceKindIndex<'catalog> {
    mappings: HashMap<&'catalog str, ServiceKindMapping<'catalog>>,
}

impl<'catalog> CatalogServiceKindIndex<'catalog> {
    pub(crate) fn from_catalog(
        catalog: &'catalog RuntimeCatalog<'_>,
    ) -> Result<Self, AttributionError> {
        let mut mappings = HashMap::new();
        mappings
            .try_reserve(catalog.plans().len().saturating_mul(2))
            .map_err(|_| AttributionError::AllocationFailure)?;
        for plan in catalog.plans() {
            if !plan_emits_resource(plan) {
                continue;
            }
            add_service_alias(
                &mut mappings,
                plan.service_name(),
                plan.service_name(),
                plan,
            )?;
            let service = plan.service();
            for alias in [
                service.name().ok(),
                service.sdk_id().ok().flatten(),
                service.endpoint_prefix().ok().flatten(),
                service.arn_namespace().ok().flatten(),
            ]
            .into_iter()
            .flatten()
            {
                add_service_alias(&mut mappings, alias, plan.service_name(), plan)?;
            }
            if let Some(aliases) = crate::finance::resource_identity::canonical_cur_service_aliases(
                plan.service_name(),
            ) {
                for alias in aliases {
                    add_service_alias(&mut mappings, alias, plan.service_name(), plan)?;
                }
            }
        }
        for mapping in mappings.values_mut() {
            mapping
                .kinds
                .sort_unstable_by(|left, right| left.as_str().cmp(right.as_str()));
        }
        Ok(Self { mappings })
    }

    fn mapping_for(
        &self,
        key: &crate::finance::resource_identity::CurResourceKey,
    ) -> Result<&ServiceKindMapping<'catalog>, AttributionError> {
        let Some(mapping) = self.mappings.get(key.service().as_str()) else {
            return Err(AttributionError::ServiceMapping(
                UnresolvedReason::ServiceMappingMissing,
            ));
        };
        if mapping.conflicting {
            return Err(AttributionError::ServiceMapping(
                UnresolvedReason::ServiceMappingConflict,
            ));
        }
        if mapping.kinds.is_empty() {
            return Err(AttributionError::ServiceMapping(
                UnresolvedReason::UnsupportedCatalogPlan,
            ));
        }
        Ok(mapping)
    }
}

fn add_service_alias<'catalog>(
    mappings: &mut HashMap<&'catalog str, ServiceKindMapping<'catalog>>,
    alias: &'catalog str,
    service_name: &'catalog str,
    plan: &'catalog inventory_core::catalog::runtime::CallablePlan<'_>,
) -> Result<(), AttributionError> {
    if !mappings.contains_key(alias) {
        mappings
            .try_reserve(1)
            .map_err(|_| AttributionError::AllocationFailure)?;
    }
    let mapping = mappings.entry(alias).or_insert_with(|| ServiceKindMapping {
        service_name,
        conflicting: false,
        kinds: Vec::new(),
    });
    if mapping.service_name != service_name {
        mapping.conflicting = true;
        return Ok(());
    }
    if plan_emission_enabled(plan) {
        add_plan_emissions(mapping, plan.resource_emissions().iter())?;
    }
    Ok(())
}

fn add_plan_emissions<'catalog>(
    mapping: &mut ServiceKindMapping<'catalog>,
    emissions: impl Iterator<Item = &'catalog ResourceEmissionPlan>,
) -> Result<(), AttributionError> {
    for emission in emissions {
        add_candidate_kind(mapping, emission.kind())?;
        if let Some(classification) = emission.classification() {
            for (_, kind) in classification.variants.iter() {
                add_candidate_kind(mapping, kind)?;
            }
        }
    }
    Ok(())
}

fn add_candidate_kind<'catalog>(
    mapping: &mut ServiceKindMapping<'catalog>,
    kind: &'catalog Kind,
) -> Result<(), AttributionError> {
    if mapping.kinds.contains(&kind) {
        return Ok(());
    }
    reserve_candidate_kind(mapping.kinds.len())?;
    mapping
        .kinds
        .try_reserve(1)
        .map_err(|_| AttributionError::AllocationFailure)?;
    mapping.kinds.push(kind);
    Ok(())
}

fn reserve_candidate_kind(actual: usize) -> Result<(), AttributionError> {
    if actual >= MAX_CANDIDATE_RESOURCE_KINDS {
        return Err(AttributionError::CandidateLimitExceeded {
            actual: actual.saturating_add(1),
            limit: MAX_CANDIDATE_RESOURCE_KINDS,
        });
    }
    Ok(())
}

fn resolve_unique_node<'data, 'scope>(
    key: &crate::finance::resource_identity::CurResourceKey,
    service_kinds: &CatalogServiceKindIndex<'_>,
    graph: &CanonicalGraph<'data>,
    index: &NeighborhoodAssessmentIndex<'_, 'data, 'scope>,
) -> Result<Attribution<'data>, AttributionError> {
    let mapping = match service_kinds.mapping_for(key) {
        Ok(mapping) => mapping,
        Err(AttributionError::ServiceMapping(reason)) => {
            return Ok(Attribution::Unresolved(reason));
        }
        Err(error) => return Err(error),
    };
    if !decision::candidate_scan_is_bounded(mapping.kinds.len(), MAX_CANDIDATE_RESOURCE_KINDS) {
        return Err(AttributionError::CandidateLimitExceeded {
            actual: mapping.kinds.len(),
            limit: MAX_CANDIDATE_RESOURCE_KINDS,
        });
    }
    let mut matched = None;
    for kind in &mapping.kinds {
        let candidate = graph.nodes().binary_search_by(|node| {
            node.account
                .as_str()
                .cmp(key.account().as_str())
                .then_with(|| node.region.as_str().cmp(key.region().as_str()))
                .then_with(|| node.kind.as_str().cmp(kind.as_str()))
                .then_with(|| node.id.as_str().cmp(key.resource_id().as_str()))
        });
        let Ok(position) = candidate else {
            continue;
        };
        let Some(node) = graph.nodes().get(position) else {
            continue;
        };
        if !decision::candidate_identity_matches(
            node.account == *key.account(),
            node.region == *key.region(),
            node.id == *key.resource_id(),
            node.kind == **kind,
        ) {
            continue;
        }
        if decision::candidate_match_is_ambiguous(matched.is_some()) {
            return Ok(Attribution::Unresolved(
                UnresolvedReason::AmbiguousResourceMatch,
            ));
        }
        matched = Some(*node);
    }
    let Some(node) = matched else {
        return Ok(Attribution::Unresolved(UnresolvedReason::NoResourceMatch));
    };
    validate_neighborhood(node, index)
}

fn plan_emits_resource(plan: &inventory_core::catalog::runtime::CallablePlan<'_>) -> bool {
    if matches!(
        plan.purpose(),
        PlanPurpose::RegionDiscovery { .. }
            | PlanPurpose::TagEndpoint(_)
            | PlanPurpose::EndpointDiscovery
    ) {
        return false;
    }
    plan_emission_enabled(plan)
}

fn plan_emission_enabled(plan: &inventory_core::catalog::runtime::CallablePlan<'_>) -> bool {
    if plan.branches().is_empty() {
        plan.effective_emission(None) == Emission::EmitMetadata
    } else {
        plan.branches()
            .iter()
            .any(|branch| plan.effective_emission(Some(branch)) == Emission::EmitMetadata)
    }
}

fn validate_neighborhood<'data, 'scope>(
    node: &'data ResourceKey,
    index: &NeighborhoodAssessmentIndex<'_, 'data, 'scope>,
) -> Result<Attribution<'data>, AttributionError> {
    let endpoint = Endpoint::new(
        node.account.as_str(),
        node.region.as_str(),
        node.kind.as_str(),
        node.id.as_str(),
    )
    .map_err(|_| GraphError::InvalidEndpoint)?;
    let assessment = index.assess(endpoint)?;
    if decision::ambiguous_relationship_takes_precedence(
        assessment.reference_state == ReferenceState::Ambiguous,
    ) {
        return Ok(Attribution::Unresolved(
            UnresolvedReason::AmbiguousRelationship,
        ));
    }
    if assessment.scope_state != ScopeState::Complete {
        return Ok(Attribution::Unresolved(
            UnresolvedReason::IncompleteScopeEvidence,
        ));
    }
    if !decision::unique_candidate_has_complete_evidence(
        true,
        false,
        1,
        assessment.scope_state == ScopeState::Complete,
        assessment.reference_state == ReferenceState::Complete,
    ) {
        return Ok(Attribution::Unresolved(
            UnresolvedReason::IncompleteReferenceEvidence,
        ));
    }
    Ok(Attribution::Matched(node))
}
