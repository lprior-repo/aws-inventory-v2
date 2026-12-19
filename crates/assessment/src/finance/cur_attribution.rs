use crate::evidence::edge::{ReferenceState, ScopeState};
use crate::finance::bill::{
    BillCalculationStatus, BillContribution, BillEvidenceQualification, BillKey, BillReconciliation,
    BillSourceEvidence, BillTotal,
};
use crate::finance::cur2_adapter::Cur2Line;
use crate::finance::resource_identity::{
    CurResourceIdentity, UnmatchedReason, normalize_cur_line,
};
use crate::maps::graph::{
    CanonicalGraph, GraphError, NeighborhoodAssessmentIndex, SnapshotCoverage,
};
use crate::prices::p01::Money;
use crate::snapshot::s05::Endpoint;
use inventory_core::catalog::runtime::{Emission, PlanPurpose, RuntimeCatalog};
use inventory_core::catalog::CatalogError;
use inventory_core::inventory::{Kind, ResourceKey};
use std::collections::HashMap;
use thiserror::Error;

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
    #[error(transparent)]
    Catalog(#[from] CatalogError),
}

pub fn attribute_reconciliation<'bill, 'line, 'data, 'scope>(
    bill: &'bill BillReconciliation<'bill, 'line>,
    catalog: &RuntimeCatalog<'_>,
    graph: &CanonicalGraph<'data>,
    index: &NeighborhoodAssessmentIndex<'_, 'data, 'scope>,
) -> Result<AttributionReport<'bill, 'line, 'data>, AttributionError> {
    let service_kinds = service_kind_index(catalog)?;
    let mut contributions = Vec::new();
    contributions
        .try_reserve_exact(bill.contributions().len())
        .map_err(|_| AttributionError::AllocationFailure)?;
    let mut matched_count = 0usize;
    for contribution in bill.contributions() {
        let attribution = attribute_one(contribution, &service_kinds, graph, index)?;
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
    })
}

fn attribute_one<'data, 'scope>(
    contribution: &BillContribution<'_, '_>,
    service_kinds: &HashMap<&str, ServiceKindMapping<'_>>,
    graph: &CanonicalGraph<'data>,
    index: &NeighborhoodAssessmentIndex<'_, 'data, 'scope>,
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
    resolve_unique_node(&key, service_kinds, graph, index)
}

struct ServiceKindMapping<'catalog> {
    service_name: &'catalog str,
    conflicting: bool,
    kinds: Vec<&'catalog Kind>,
    has_resource_plan: bool,
}

fn service_kind_index<'catalog>(
    catalog: &'catalog RuntimeCatalog<'_>,
) -> Result<HashMap<&'catalog str, ServiceKindMapping<'catalog>>, AttributionError> {
    let mut mappings = HashMap::new();
    mappings
        .try_reserve(catalog.plans().len().saturating_mul(2))
        .map_err(|_| AttributionError::AllocationFailure)?;
    for plan in catalog.plans() {
        let service_name = plan.service_name();
        if !plan_emits_resource(plan) {
            add_unsupported_alias(&mut mappings, service_name, service_name)?;
            continue;
        }
        add_service_alias(&mut mappings, service_name, service_name, plan)?;
    }
    for mapping in mappings.values_mut() {
        mapping.kinds.sort_unstable_by(|left, right| left.as_str().cmp(right.as_str()));
    }
    Ok(mappings)
}

fn add_unsupported_alias<'catalog>(
    mappings: &mut HashMap<&'catalog str, ServiceKindMapping<'catalog>>,
    alias: &'catalog str,
    service_name: &'catalog str,
) -> Result<(), AttributionError> {
    if !mappings.contains_key(alias) {
        mappings.try_reserve(1).map_err(|_| AttributionError::AllocationFailure)?;
    }
    let mapping = mappings.entry(alias).or_insert_with(|| ServiceKindMapping {
        service_name,
        conflicting: false,
        kinds: Vec::new(),
        has_resource_plan: false,
    });
    if mapping.service_name != service_name {
        mapping.conflicting = true;
    }
    Ok(())
}

fn add_service_alias<'catalog>(
    mappings: &mut HashMap<&'catalog str, ServiceKindMapping<'catalog>>,
    alias: &'catalog str,
    service_name: &'catalog str,
    plan: &'catalog inventory_core::catalog::runtime::CallablePlan<'_>,
) -> Result<(), AttributionError> {
    if !mappings.contains_key(alias) {
        mappings.try_reserve(1).map_err(|_| AttributionError::AllocationFailure)?;
    }
    let mapping = mappings.entry(alias).or_insert_with(|| ServiceKindMapping {
        service_name,
        conflicting: false,
        kinds: Vec::new(),
        has_resource_plan: true,
    });
    mapping.has_resource_plan = true;
    if mapping.service_name != service_name {
        mapping.conflicting = true;
    }
    for emission in plan.resource_emissions().iter() {
        let kind = emission.kind();
        if !mapping.kinds.contains(&kind) {
            mapping.kinds.try_reserve(1).map_err(|_| AttributionError::AllocationFailure)?;
            mapping.kinds.push(kind);
        }
        if let Some(classification) = emission.classification() {
            for (_, kind) in classification.variants.iter() {
                if !mapping.kinds.contains(&kind) {
                    mapping.kinds.try_reserve(1).map_err(|_| AttributionError::AllocationFailure)?;
                    mapping.kinds.push(kind);
                }
            }
        }
    }
    Ok(())
}

fn resolve_unique_node<'data, 'scope>(
    key: &crate::finance::resource_identity::CurResourceKey,
    service_kinds: &HashMap<&str, ServiceKindMapping<'_>>,
    graph: &CanonicalGraph<'data>,
    index: &NeighborhoodAssessmentIndex<'_, 'data, 'scope>,
) -> Result<Attribution<'data>, AttributionError> {
    let Some(mapping) = service_kinds.get(key.service().as_str()) else {
        return Ok(Attribution::Unresolved(UnresolvedReason::ServiceMappingMissing));
    };
    if mapping.conflicting {
        return Ok(Attribution::Unresolved(UnresolvedReason::ServiceMappingConflict));
    }
    let mut matched = None;
    for kind in &mapping.kinds {
        let candidate = graph.nodes().binary_search_by(|node| {
            node.account.as_str().cmp(key.account().as_str())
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
        if matched.is_some() {
            return Ok(Attribution::Unresolved(UnresolvedReason::AmbiguousResourceMatch));
        }
        matched = Some(*node);
    }
    let Some(node) = matched else {
        return Ok(Attribution::Unresolved(UnresolvedReason::NoResourceMatch));
    };
    validate_neighborhood(node, index)
}

fn plan_emits_resource(plan: &inventory_core::catalog::runtime::CallablePlan<'_>) -> bool {
    if matches!(plan.purpose(), PlanPurpose::TagEndpoint(_) | PlanPurpose::EndpointDiscovery) {
        return false;
    }
    plan.emission() == Emission::EmitMetadata
        || plan
            .branches()
            .iter()
            .any(|branch| plan.effective_emission(Some(branch)) == Emission::EmitMetadata)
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
    if assessment.scope_state != ScopeState::Complete {
        return Ok(Attribution::Unresolved(
            UnresolvedReason::IncompleteScopeEvidence,
        ));
    }
    if assessment.reference_state == ReferenceState::Ambiguous {
        return Ok(Attribution::Unresolved(
            UnresolvedReason::AmbiguousRelationship,
        ));
    }
    if assessment.reference_state != ReferenceState::Complete {
        return Ok(Attribution::Unresolved(
            UnresolvedReason::IncompleteReferenceEvidence,
        ));
    }
    Ok(Attribution::Matched(node))
}
