use inventory_core::inventory::{EdgeSource, Kind, Relation};

use crate::evidence::edge::ScopeEvidence;
use crate::maps::graph::{CanonicalGraph, GraphError, SnapshotCoverage};
use crate::ops::service_retirement::{FeatureVersion, RetirementNotice, ServiceName};
use crate::snapshot::s05::{Endpoint, ReferenceOutcome, Resolution, ResolutionStatus};

#[path = "retirement_impact/status.rs"]
mod status;
pub use status::RetirementImpactStatus;

#[path = "retirement_impact/decision.rs"]
mod decision;

pub const MAX_RETIREMENT_MAPPINGS: usize = 256;
pub const MAX_RETIREMENT_IMPACTS: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelationshipEndpoint {
    From,
    To,
}

#[derive(Clone, Copy, Debug)]
pub struct ServiceRelationKind<'a> {
    pub service: &'a ServiceName,
    pub feature_version: &'a FeatureVersion,
    pub relation: &'a Relation,
    pub endpoint: RelationshipEndpoint,
    pub kind: &'a Kind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelationshipUncertainty {
    Unresolved,
    UnverifiedClaim,
    AmbiguousClaim,
}

#[derive(Clone, Copy, Debug)]
pub struct RetirementImpact<'a> {
    pub endpoint: Endpoint<'a>,
    pub relationship: &'a ReferenceOutcome<'a>,
    pub endpoint_role: RelationshipEndpoint,
    pub source: EdgeSource,
}

#[derive(Clone, Copy, Debug)]
pub struct UncertainRelationship<'a> {
    pub relationship: &'a ReferenceOutcome<'a>,
    pub scope_endpoint: Option<Endpoint<'a>>,
    pub reason: RelationshipUncertainty,
}

#[derive(Default)]
struct RetirementImpactAccumulation<'data> {
    candidate_endpoints: Vec<Endpoint<'data>>,
    impacts: Vec<RetirementImpact<'data>>,
    ambiguous: Vec<RetirementImpact<'data>>,
    uncertain: Vec<UncertainRelationship<'data>>,
}

#[derive(Clone, Debug)]
#[cfg_attr(flux, flux::refined_by(absence: bool))]
pub struct RetirementImpactReport<'a> {
    pub status: RetirementImpactStatus,
    pub snapshot_coverage: SnapshotCoverage,
    pub relevant_scopes: usize,
    pub complete_scopes: usize,
    pub impacts: Vec<RetirementImpact<'a>>,
    pub ambiguous: Vec<RetirementImpact<'a>>,
    pub ambiguous_endpoints: Vec<Endpoint<'a>>,
    pub uncertain: Vec<UncertainRelationship<'a>>,
    #[cfg_attr(flux, flux::field(bool[absence]))]
    pub absence_asserted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum RetirementImpactError {
    #[error("retirement mapping count {actual} exceeds limit {limit}")]
    MappingLimitExceeded { actual: usize, limit: usize },
    #[error("retirement impact output exceeds limit {limit}")]
    ImpactLimitExceeded { limit: usize },
    #[error("retirement impact allocation failed")]
    Allocation,
    #[error("retirement scope assessment failed: {0}")]
    Graph(#[from] GraphError),
}

fn mapping_applies(mapping: &ServiceRelationKind<'_>, notice: &RetirementNotice) -> bool {
    mapping.service == notice.service() && mapping.feature_version == notice.feature_version()
}

fn same_mapping(left: &ServiceRelationKind<'_>, right: &ServiceRelationKind<'_>) -> bool {
    left.service == right.service
        && left.feature_version == right.feature_version
        && left.relation == right.relation
        && left.endpoint == right.endpoint
        && left.kind == right.kind
}

fn first_mapping(index: usize, mappings: &[ServiceRelationKind<'_>]) -> bool {
    let Some(mapping) = mappings.get(index) else {
        return false;
    };
    !mappings.get(..index).is_some_and(|earlier| {
        earlier
            .iter()
            .any(|candidate| same_mapping(candidate, mapping))
    })
}

fn mapping_matches_relation(
    mapping: &ServiceRelationKind<'_>,
    notice: &RetirementNotice,
    relationship: &ReferenceOutcome<'_>,
) -> bool {
    mapping_applies(mapping, notice) && mapping.relation.as_str() == relationship.relation()
}

fn endpoint_matches(endpoint: &Endpoint<'_>, kind: &Kind, selector: Option<&str>) -> bool {
    decision::endpoint_matches_text(endpoint.kind(), endpoint.id(), kind.as_str(), selector)
}

fn reference_matches(
    relationship: &ReferenceOutcome<'_>,
    kind: &Kind,
    selector: Option<&str>,
) -> bool {
    let target = relationship.target();
    (target.kind() == kind.as_str() || target.candidate_kinds().contains(&kind.as_str()))
        && selector.is_none_or(|resource_id| target.value() == resource_id)
}

fn outcome_matches_mapping(
    mapping: &ServiceRelationKind<'_>,
    notice: &RetirementNotice,
    relationship: &ReferenceOutcome<'_>,
) -> bool {
    if !mapping_matches_relation(mapping, notice, relationship) {
        return false;
    }
    let selector = notice.resource().map(|resource| resource.as_str());
    match mapping.endpoint {
        RelationshipEndpoint::From => {
            endpoint_matches(&relationship.from(), mapping.kind, selector)
        }
        RelationshipEndpoint::To => match relationship.claimed_resolution() {
            Resolution::Resolved(endpoint) => endpoint_matches(endpoint, mapping.kind, selector),
            Resolution::Ambiguous(candidates) => candidates
                .iter()
                .any(|candidate| endpoint_matches(candidate, mapping.kind, selector)),
            Resolution::Unresolved => reference_matches(relationship, mapping.kind, selector),
        },
    }
}

fn relevant_endpoint(
    mapping: &ServiceRelationKind<'_>,
    notice: &RetirementNotice,
    endpoint: &Endpoint<'_>,
) -> bool {
    mapping_applies(mapping, notice)
        && endpoint_matches(
            endpoint,
            mapping.kind,
            notice.resource().map(|resource| resource.as_str()),
        )
}

fn relationship_matches_notice_selector(
    notice: &RetirementNotice,
    relationship: &ReferenceOutcome<'_>,
) -> bool {
    let Some(selector) = notice.resource().map(|resource| resource.as_str()) else {
        return true;
    };
    relationship.from().id() == selector
        || match relationship.claimed_resolution() {
            Resolution::Resolved(endpoint) => endpoint.id() == selector,
            Resolution::Ambiguous(candidates) => {
                candidates.iter().any(|endpoint| endpoint.id() == selector)
            }
            Resolution::Unresolved => relationship.target().value() == selector,
        }
}

fn relationship_has_compatible_mapping(
    notice: &RetirementNotice,
    mappings: &[ServiceRelationKind<'_>],
    relationship: &ReferenceOutcome<'_>,
) -> bool {
    mappings.iter().enumerate().any(|(index, mapping)| {
        first_mapping(index, mappings) && outcome_matches_mapping(mapping, notice, relationship)
    })
}

fn has_incompatible_observed_mapping(
    notice: &RetirementNotice,
    mappings: &[ServiceRelationKind<'_>],
    graph: &CanonicalGraph<'_>,
) -> bool {
    mapping_applies_any(notice, mappings)
        && graph.edges().iter().any(|relationship| {
            relationship_matches_notice_selector(notice, relationship)
                && !relationship_has_compatible_mapping(notice, mappings, relationship)
        })
}

fn outcome_uncertainty(relationship: &ReferenceOutcome<'_>) -> Option<RelationshipUncertainty> {
    match relationship.claimed_resolution() {
        Resolution::Unresolved => Some(RelationshipUncertainty::Unresolved),
        Resolution::Ambiguous(_)
            if relationship.resolution() == ResolutionStatus::VerifiedAmbiguous =>
        {
            Some(RelationshipUncertainty::AmbiguousClaim)
        }
        Resolution::Ambiguous(_) => Some(RelationshipUncertainty::UnverifiedClaim),
        Resolution::Resolved(_)
            if relationship.resolution()
                != crate::snapshot::s05::ResolutionStatus::VerifiedResolved =>
        {
            Some(RelationshipUncertainty::UnverifiedClaim)
        }
        Resolution::Resolved(_) => None,
    }
}

fn push_bounded<T>(rows: &mut Vec<T>, row: T) -> Result<(), RetirementImpactError> {
    if rows.len() >= MAX_RETIREMENT_IMPACTS {
        return Err(RetirementImpactError::ImpactLimitExceeded {
            limit: MAX_RETIREMENT_IMPACTS,
        });
    }
    if rows.len() == rows.capacity() {
        rows.try_reserve(1)
            .map_err(|_| RetirementImpactError::Allocation)?;
    }
    rows.push(row);
    Ok(())
}

fn push_unique_endpoint<'data>(
    endpoints: &mut Vec<Endpoint<'data>>,
    endpoint: &Endpoint<'data>,
) -> Result<(), RetirementImpactError> {
    if !endpoints.contains(endpoint) {
        push_bounded(endpoints, *endpoint)?;
    }
    Ok(())
}
fn push_unique_impact<'data>(
    impacts: &mut Vec<RetirementImpact<'data>>,
    impact: &RetirementImpact<'data>,
) -> Result<(), RetirementImpactError> {
    if impacts.iter().any(|existing| {
        existing.endpoint == impact.endpoint
            && existing.endpoint_role == impact.endpoint_role
            && std::ptr::eq(existing.relationship, impact.relationship)
    }) {
        return Ok(());
    }
    push_bounded(impacts, *impact)
}

#[derive(Clone, Copy)]
struct RetirementImpactScopeCoverage {
    mapped: bool,
    snapshot_complete: bool,
    relevant_scopes: usize,
    complete_scopes: usize,
    ambiguous_references: usize,
    unresolved_references: usize,
    unverified_references: usize,
    incompatible_observed_mapping: bool,
}

struct RetirementImpactContext<'a, 'data, 'scope> {
    notice: &'a RetirementNotice,
    mappings: &'scope [ServiceRelationKind<'data>],
    graph: &'a CanonicalGraph<'data>,
    index: &'a crate::maps::graph::NeighborhoodAssessmentIndex<'a, 'data, 'scope>,
}

fn scope_coverage(
    RetirementImpactContext {
        notice,
        mappings,
        graph,
        index,
    }: &RetirementImpactContext<'_, '_, '_>,
) -> Result<RetirementImpactScopeCoverage, RetirementImpactError> {
    let mut relevant_scopes = 0usize;
    let mut complete_scopes = 0usize;
    let mut ambiguous_references = 0usize;
    let mut unresolved_references = 0usize;
    let mut unverified_references = 0usize;
    let mapped = mapping_applies_any(notice, mappings);
    if !mapped {
        return Ok(RetirementImpactScopeCoverage {
            mapped,
            snapshot_complete: graph.coverage() == SnapshotCoverage::Complete,
            relevant_scopes,
            complete_scopes,
            ambiguous_references,
            unresolved_references,
            unverified_references,
            incompatible_observed_mapping: false,
        });
    }
    for resource in graph.nodes() {
        let endpoint = Endpoint::new(
            resource.account.as_str(),
            resource.region.as_str(),
            resource.kind.as_str(),
            resource.id.as_str(),
        )
        .map_err(|_| GraphError::InvalidEndpoint)?;
        if !mappings.iter().enumerate().any(|(mapping_index, mapping)| {
            first_mapping(mapping_index, mappings) && relevant_endpoint(mapping, notice, &endpoint)
        }) {
            continue;
        }
        relevant_scopes = relevant_scopes.saturating_add(1);
        let assessment = index.assess(endpoint)?;
        let has_relationships = !assessment.forward.is_empty() || !assessment.reverse.is_empty();
        let reference_evidence = decision::scope_reference_evidence_for_state(
            has_relationships,
            assessment.reference_state,
        );
        let (ambiguous_count, unresolved_count, unverified_count) =
            decision::scope_reference_uncertainty_counts(reference_evidence);
        ambiguous_references = ambiguous_references.saturating_add(ambiguous_count);
        unresolved_references = unresolved_references.saturating_add(unresolved_count);
        unverified_references = unverified_references.saturating_add(unverified_count);
        if decision::retirement_scope_complete(assessment.scope_state, reference_evidence) {
            complete_scopes = complete_scopes.saturating_add(1);
        }
    }
    let incompatible_observed_mapping = has_incompatible_observed_mapping(notice, mappings, graph);
    Ok(RetirementImpactScopeCoverage {
        mapped,
        snapshot_complete: graph.coverage() == SnapshotCoverage::Complete,
        relevant_scopes,
        complete_scopes,
        ambiguous_references,
        unresolved_references,
        unverified_references,
        incompatible_observed_mapping,
    })
}

fn record_impact<'data>(
    impacts: &mut Vec<RetirementImpact<'data>>,
    mapping: &ServiceRelationKind<'_>,
    relationship: &'data ReferenceOutcome<'data>,
) -> Result<(), RetirementImpactError> {
    let Resolution::Resolved(target) = relationship.claimed_resolution() else {
        return Ok(());
    };
    let endpoint = match mapping.endpoint {
        RelationshipEndpoint::From => relationship.from(),
        RelationshipEndpoint::To => *target,
    };
    push_unique_impact(
        impacts,
        &RetirementImpact {
            endpoint,
            relationship,
            endpoint_role: mapping.endpoint,
            source: relationship.provenance(),
        },
    )
}

fn append_ambiguous_candidates<'data>(
    output: &mut Vec<RetirementImpact<'data>>,
    mapping: &ServiceRelationKind<'_>,
    notice: &RetirementNotice,
    relationship: &'data ReferenceOutcome<'data>,
) -> Result<(), RetirementImpactError> {
    if mapping.endpoint != RelationshipEndpoint::To {
        return Ok(());
    }
    let selector = notice.resource().map(|resource| resource.as_str());
    if let Resolution::Ambiguous(candidates) = relationship.claimed_resolution() {
        for endpoint in candidates
            .iter()
            .copied()
            .filter(|endpoint| endpoint_matches(endpoint, mapping.kind, selector))
        {
            push_unique_impact(
                output,
                &RetirementImpact {
                    endpoint,
                    relationship,
                    endpoint_role: mapping.endpoint,
                    source: relationship.provenance(),
                },
            )?;
        }
    }
    Ok(())
}

fn selector_candidates<'data>(
    notice: &RetirementNotice,
    mappings: &[ServiceRelationKind<'_>],
    graph: &CanonicalGraph<'data>,
    output: &mut Vec<Endpoint<'data>>,
) -> Result<(), RetirementImpactError> {
    if notice.resource().is_none() || !mapping_applies_any(notice, mappings) {
        return Ok(());
    }
    for node in graph.nodes() {
        let endpoint = Endpoint::new(
            node.account.as_str(),
            node.region.as_str(),
            node.kind.as_str(),
            node.id.as_str(),
        )
        .map_err(|_| GraphError::InvalidEndpoint)?;
        let mapped_target = mappings.iter().enumerate().any(|(mapping_index, mapping)| {
            first_mapping(mapping_index, mappings) && relevant_endpoint(mapping, notice, &endpoint)
        });
        if mapped_target && !output.contains(&endpoint) {
            push_bounded(output, endpoint)?;
        }
    }
    Ok(())
}

fn mapping_applies_any(notice: &RetirementNotice, mappings: &[ServiceRelationKind<'_>]) -> bool {
    mappings
        .iter()
        .enumerate()
        .any(|(index, mapping)| first_mapping(index, mappings) && mapping_applies(mapping, notice))
}

fn collect_relationship_results<'a, 'data, 'scope>(
    RetirementImpactContext {
        notice,
        mappings,
        graph,
        index,
    }: &RetirementImpactContext<'a, 'data, 'scope>,
    accumulated: &mut RetirementImpactAccumulation<'data>,
) -> Result<(), RetirementImpactError> {
    for node in graph.nodes() {
        let endpoint = Endpoint::new(
            node.account.as_str(),
            node.region.as_str(),
            node.kind.as_str(),
            node.id.as_str(),
        )
        .map_err(|_| GraphError::InvalidEndpoint)?;
        let assessment = index.assess(endpoint)?;
        let relevant_scope = mappings.iter().enumerate().any(|(mapping_index, mapping)| {
            first_mapping(mapping_index, mappings) && relevant_endpoint(mapping, notice, &endpoint)
        });
        if relevant_scope {
            for relationship in assessment.forward {
                collect_scope_uncertainty(&endpoint, relationship, &mut accumulated.uncertain)?;
            }
            for reverse in assessment.reverse {
                collect_scope_uncertainty(
                    &endpoint,
                    reverse.outcome(),
                    &mut accumulated.uncertain,
                )?;
            }
        }
        for relationship in assessment.forward {
            collect_relationship_mapping_results(notice, mappings, relationship, accumulated)?;
        }
    }
    Ok(())
}

fn uncertainty_scope_endpoint<'data>(
    mapping: &ServiceRelationKind<'_>,
    notice: &RetirementNotice,
    relationship: &ReferenceOutcome<'data>,
) -> Option<Endpoint<'data>> {
    match mapping.endpoint {
        RelationshipEndpoint::From => Some(relationship.from()),
        RelationshipEndpoint::To => match relationship.claimed_resolution() {
            Resolution::Resolved(endpoint) => Some(*endpoint),
            Resolution::Ambiguous(candidates) => candidates.iter().copied().find(|endpoint| {
                endpoint_matches(
                    endpoint,
                    mapping.kind,
                    notice.resource().map(|resource| resource.as_str()),
                )
            }),
            Resolution::Unresolved => None,
        },
    }
}

fn record_uncertainty<'data>(
    relationship: &'data ReferenceOutcome<'data>,
    scope_endpoint: Option<&Endpoint<'data>>,
    reason: RelationshipUncertainty,
    uncertain: &mut Vec<UncertainRelationship<'data>>,
) -> Result<(), RetirementImpactError> {
    if uncertain.iter().any(|row| {
        std::ptr::eq(row.relationship, relationship)
            && row.scope_endpoint.as_ref() == scope_endpoint
    }) {
        return Ok(());
    }
    if let Some(present_scope_endpoint) = scope_endpoint
        && let Some(existing) = uncertain.iter_mut().find(|row| {
            std::ptr::eq(row.relationship, relationship) && row.scope_endpoint.is_none()
        })
    {
        existing.scope_endpoint = Some(*present_scope_endpoint);
        return Ok(());
    }
    push_bounded(
        uncertain,
        UncertainRelationship {
            relationship,
            scope_endpoint: scope_endpoint.copied(),
            reason,
        },
    )
}

fn collect_scope_uncertainty<'data>(
    scope_endpoint: &Endpoint<'data>,
    relationship: &'data ReferenceOutcome<'data>,
    uncertain: &mut Vec<UncertainRelationship<'data>>,
) -> Result<(), RetirementImpactError> {
    if let Some(reason) = outcome_uncertainty(relationship) {
        record_uncertainty(relationship, Some(scope_endpoint), reason, uncertain)?;
    }
    Ok(())
}

fn collect_relationship_mapping_results<'data>(
    notice: &RetirementNotice,
    mappings: &[ServiceRelationKind<'_>],
    relationship: &'data ReferenceOutcome<'data>,
    accumulated: &mut RetirementImpactAccumulation<'data>,
) -> Result<(), RetirementImpactError> {
    for (mapping_index, mapping) in mappings.iter().enumerate() {
        if !first_mapping(mapping_index, mappings)
            || !outcome_matches_mapping(mapping, notice, relationship)
        {
            continue;
        }
        if let Some(reason) = outcome_uncertainty(relationship) {
            let scope_endpoint = uncertainty_scope_endpoint(mapping, notice, relationship);
            record_uncertainty(
                relationship,
                scope_endpoint.as_ref(),
                reason,
                &mut accumulated.uncertain,
            )?;
            if reason == RelationshipUncertainty::AmbiguousClaim {
                append_ambiguous_candidates(
                    &mut accumulated.ambiguous,
                    mapping,
                    notice,
                    relationship,
                )?;
            }
        } else {
            record_impact(&mut accumulated.impacts, mapping, relationship)?;
        }
    }
    Ok(())
}

fn outcome_counts(uncertain: &[UncertainRelationship<'_>]) -> (usize, usize, usize) {
    let ambiguous = uncertain
        .iter()
        .filter(|row| {
            row.scope_endpoint.is_none() && row.reason == RelationshipUncertainty::AmbiguousClaim
        })
        .count();
    let unresolved = uncertain
        .iter()
        .filter(|row| {
            row.scope_endpoint.is_none() && row.reason == RelationshipUncertainty::Unresolved
        })
        .count();
    let unverified = uncertain
        .iter()
        .filter(|row| {
            row.scope_endpoint.is_none() && row.reason == RelationshipUncertainty::UnverifiedClaim
        })
        .count();
    (ambiguous, unresolved, unverified)
}

fn add_ambiguous_endpoints<'data>(
    ambiguous: &[RetirementImpact<'data>],
    endpoints: &mut Vec<Endpoint<'data>>,
) -> Result<(), RetirementImpactError> {
    for impact in ambiguous {
        push_unique_endpoint(endpoints, &impact.endpoint)?;
    }
    Ok(())
}

fn build_report<'data>(
    notice: &RetirementNotice,
    graph: &CanonicalGraph<'data>,
    accumulated: &mut RetirementImpactAccumulation<'data>,
    scope_coverage: &RetirementImpactScopeCoverage,
) -> Result<RetirementImpactReport<'data>, RetirementImpactError> {
    let RetirementImpactAccumulation {
        candidate_endpoints,
        impacts,
        mut ambiguous,
        uncertain,
    } = std::mem::take(accumulated);
    let identity_ambiguity = notice.resource().is_some() && candidate_endpoints.len() > 1;
    let mut ambiguous_endpoints = if identity_ambiguity {
        candidate_endpoints
    } else {
        Vec::new()
    };
    add_ambiguous_endpoints(&ambiguous, &mut ambiguous_endpoints)?;
    let (ambiguous_claims, unresolved, unverified) = outcome_counts(&uncertain);
    let relationship_ambiguous = !ambiguous.is_empty() && scope_coverage.ambiguous_references > 0;
    let ambiguity_count = ambiguous_claims
        .saturating_add(usize::from(relationship_ambiguous))
        .saturating_add(usize::from(identity_ambiguity));
    let unresolved_count = unresolved.saturating_add(scope_coverage.unresolved_references);
    let unverified_count = unverified.saturating_add(scope_coverage.unverified_references);
    let coverage = decision::RetirementImpactCoverage {
        mapped: scope_coverage.mapped,
        snapshot_complete: scope_coverage.snapshot_complete,
        relevant_scopes: scope_coverage.relevant_scopes,
        complete_scopes: scope_coverage.complete_scopes,
        incompatible_observed_mapping: scope_coverage.incompatible_observed_mapping,
    };
    let counts = decision::RetirementImpactCounts {
        impacts: impacts.len(),
        ambiguous: ambiguity_count,
        unresolved: unresolved_count,
        unverified: unverified_count,
    };
    let (status, absence_asserted) = decision::retirement_impact_decision(&coverage, &counts);
    let reported_impacts = if identity_ambiguity {
        for impact in impacts {
            push_unique_impact(&mut ambiguous, &impact)?;
        }
        Vec::new()
    } else {
        impacts
    };
    Ok(RetirementImpactReport {
        status,
        snapshot_coverage: graph.coverage(),
        relevant_scopes: scope_coverage.relevant_scopes,
        complete_scopes: scope_coverage.complete_scopes,
        impacts: reported_impacts,
        ambiguous,
        ambiguous_endpoints,
        uncertain,
        absence_asserted,
    })
}

pub fn resolve_retirement_impact<'data>(
    notice: &RetirementNotice,
    mappings: &[ServiceRelationKind<'data>],
    graph: &CanonicalGraph<'data>,
    scopes: &[ScopeEvidence<'_, 'data>],
) -> Result<RetirementImpactReport<'data>, RetirementImpactError> {
    if mappings.len() > MAX_RETIREMENT_MAPPINGS {
        return Err(RetirementImpactError::MappingLimitExceeded {
            actual: mappings.len(),
            limit: MAX_RETIREMENT_MAPPINGS,
        });
    }
    let index = graph.neighborhood_index(scopes)?;
    let mut accumulated = RetirementImpactAccumulation::default();
    selector_candidates(
        notice,
        mappings,
        graph,
        &mut accumulated.candidate_endpoints,
    )?;
    let context = RetirementImpactContext {
        notice,
        mappings,
        graph,
        index: &index,
    };
    collect_relationship_results(&context, &mut accumulated)?;
    let scope_coverage = scope_coverage(&context)?;
    build_report(notice, graph, &mut accumulated, &scope_coverage)
}
