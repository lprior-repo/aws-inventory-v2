#[path = "compute/decision.rs"]
mod decision;
mod report;

pub use report::ComputeReportError;

use crate::evidence::fact::Finding;
use crate::maps::graph::{CanonicalGraph, GraphError, SnapshotCoverage, SnapshotEvidence};
use crate::snapshot::s05::{Endpoint, EvidenceEdge, Reference, ReferenceOutcome, Resolution};
use inventory_core::catalog::runtime::{RelationshipPlan, RuntimeCatalog};
use inventory_core::inventory::{EdgeSource, ResourceKey};

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum ComputeError {
    #[error("compute graph allocation failed")]
    Allocation,
    #[error(transparent)]
    Graph(#[from] GraphError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComputeRelation {
    Attachment,
    Dependency,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachmentIssue {
    EndpointKinds,
    CrossScope,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ComputeLinkResolution<'a> {
    Verified(EvidenceEdge<'a>),
    Unverified,
    Unresolved,
    Ambiguous(&'a [Endpoint<'a>]),
    UnconfiguredRelation,
    InvalidAttachment(AttachmentIssue),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComputeLinkPresentation<'a> {
    outcome: &'a ReferenceOutcome<'a>,
    relation: ComputeRelation,
    resolution: ComputeLinkResolution<'a>,
}

impl<'a> ComputeLinkPresentation<'a> {
    #[must_use]
    pub fn source(&self) -> Endpoint<'a> {
        self.outcome.from()
    }

    #[must_use]
    pub fn target(&self) -> &Reference<'a> {
        self.outcome.target()
    }

    #[must_use]
    pub fn relation(&self) -> ComputeRelation {
        self.relation
    }

    #[must_use]
    pub fn provenance(&self) -> EdgeSource {
        self.outcome.provenance()
    }

    #[must_use]
    pub fn evidence_keys(&self) -> &[&'a str] {
        self.outcome.evidence_keys()
    }

    #[must_use]
    pub fn resolution(&self) -> &ComputeLinkResolution<'a> {
        &self.resolution
    }

    #[must_use]
    pub fn typed_edge(&self) -> Option<EvidenceEdge<'a>> {
        match &self.resolution {
            ComputeLinkResolution::Verified(edge) => Some(*edge),
            ComputeLinkResolution::Unverified
            | ComputeLinkResolution::Unresolved
            | ComputeLinkResolution::Ambiguous(_)
            | ComputeLinkResolution::UnconfiguredRelation
            | ComputeLinkResolution::InvalidAttachment(_) => None,
        }
    }
}

record! {
    #[derive(Debug, PartialEq)]
    pub struct ComputePresentation<'a> {
        coverage: SnapshotCoverage => value,
        attachment_coverage: SnapshotCoverage => value,
        resources: Vec<&'a ResourceKey> => borrow &[&'a ResourceKey],
        links: Vec<ComputeLinkPresentation<'a>> => borrow &[ComputeLinkPresentation<'a>],
        evidence: Vec<&'a Finding> => borrow &[&'a Finding],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct ConfiguredComputeLink<'a> {
    source_kind: &'a str,
    relation: &'a str,
    target_kind: &'a str,
}

#[cfg(kani)]
#[path = "compute/proofs.rs"]
mod proofs;

record! {
    #[derive(Debug, PartialEq)]
    pub struct ComputeGraph<'a> {
        coverage: SnapshotCoverage,
        resources: Vec<&'a ResourceKey> => borrow &[&'a ResourceKey],
        edges: Vec<&'a ReferenceOutcome<'a>> => borrow &[&'a ReferenceOutcome<'a>],
        relations_configured: Vec<bool>,
        evidence: Vec<&'a Finding> => borrow &[&'a Finding],
    }
}

impl<'a> ComputeGraph<'a> {
    pub fn from_snapshot(
        input: &SnapshotEvidence<'a>,
        catalog: &RuntimeCatalog<'_>,
    ) -> Result<Self, ComputeError> {
        let graph = CanonicalGraph::from_snapshot(input)?;
        Self::from_graph(&graph, catalog)
    }

    pub fn from_graph(
        graph: &CanonicalGraph<'a>,
        catalog: &RuntimeCatalog<'_>,
    ) -> Result<Self, ComputeError> {
        let configured_links = configured_compute_links(catalog.relationships())?;
        let resource_count = graph
            .nodes()
            .iter()
            .filter(|resource| decision::is_compute_resource_kind(resource.kind.as_str()))
            .count();
        let edge_count = graph
            .edges()
            .iter()
            .filter(|edge| retain_compute_edge(edge))
            .count();
        let mut resources = crate::try_vec_exact(resource_count, ComputeError::Allocation)?;
        resources.extend(
            graph
                .nodes()
                .iter()
                .copied()
                .filter(|resource| decision::is_compute_resource_kind(resource.kind.as_str())),
        );
        let mut edges = crate::try_vec_exact(edge_count, ComputeError::Allocation)?;
        edges.extend(
            graph
                .edges()
                .iter()
                .copied()
                .filter(|edge| retain_compute_edge(edge)),
        );
        let mut relations_configured = crate::try_vec_exact(edge_count, ComputeError::Allocation)?;
        relations_configured.extend(
            edges
                .iter()
                .map(|edge| relation_is_configured(edge, &configured_links)),
        );
        let mut evidence = crate::try_vec_exact(graph.evidence().len(), ComputeError::Allocation)?;
        evidence.extend(graph.evidence().iter().copied());
        Ok(Self {
            coverage: graph.coverage(),
            resources,
            edges,
            relations_configured,
            evidence,
        })
    }

    #[must_use]
    pub fn coverage(&self) -> SnapshotCoverage {
        self.coverage
    }

    #[must_use]
    pub fn attachment_coverage(&self) -> SnapshotCoverage {
        let observed = self
            .edges
            .iter()
            .any(|edge| edge.relation() == decision::ATTACHMENT_RELATION);
        if observed {
            SnapshotCoverage::Partial
        } else {
            SnapshotCoverage::Unobserved
        }
    }

    pub fn presentation(&self) -> Result<ComputePresentation<'a>, ComputeError> {
        let mut links = crate::try_vec_exact(self.edges.len(), ComputeError::Allocation)?;
        for (edge, configured) in self.edges.iter().zip(&self.relations_configured) {
            if let Some(link) = present_link(edge, *configured) {
                links.push(link);
            }
        }
        let mut resources = crate::try_vec_exact(self.resources.len(), ComputeError::Allocation)?;
        resources.extend(self.resources.iter().copied());
        let mut evidence = crate::try_vec_exact(self.evidence.len(), ComputeError::Allocation)?;
        evidence.extend(self.evidence.iter().copied());
        let observed = links
            .iter()
            .any(|link| link.relation == ComputeRelation::Attachment);
        Ok(ComputePresentation {
            coverage: self.coverage,
            attachment_coverage: if observed {
                SnapshotCoverage::Partial
            } else {
                SnapshotCoverage::Unobserved
            },
            resources,
            links,
            evidence,
        })
    }
}

fn configured_compute_links(
    plans: &[RelationshipPlan],
) -> Result<Vec<ConfiguredComputeLink<'_>>, ComputeError> {
    let capacity = plans
        .iter()
        .try_fold(0_usize, |count, plan| {
            if decision::is_compute_resource_kind(plan.source_kind.as_str())
                && decision::is_compute_relation(plan.relation.as_str())
            {
                count.checked_add(
                    plan.target_kinds
                        .iter()
                        .filter(|kind| decision::is_compute_resource_kind(kind.as_str()))
                        .count(),
                )
            } else {
                Some(count)
            }
        })
        .ok_or(ComputeError::Allocation)?;
    let mut links = crate::try_vec_exact(capacity, ComputeError::Allocation)?;
    for plan in plans {
        if !decision::is_compute_resource_kind(plan.source_kind.as_str())
            || !decision::is_compute_relation(plan.relation.as_str())
        {
            continue;
        }
        for target in plan
            .target_kinds
            .iter()
            .filter(|kind| decision::is_compute_resource_kind(kind.as_str()))
        {
            links.push(ConfiguredComputeLink {
                source_kind: catalog_compute_kind(plan.source_kind.as_str()),
                relation: plan.relation.as_str(),
                target_kind: catalog_compute_kind(target.as_str()),
            });
        }
    }
    links.sort_unstable();
    links.dedup();
    Ok(links)
}

fn catalog_admits(
    links: &[ConfiguredComputeLink<'_>],
    source_kind: &str,
    relation: &str,
    target_kind: &str,
) -> bool {
    links
        .binary_search(&ConfiguredComputeLink {
            source_kind: catalog_compute_kind(source_kind),
            relation,
            target_kind: catalog_compute_kind(target_kind),
        })
        .is_ok()
}

fn catalog_compute_kind(kind: &str) -> &str {
    match kind {
        decision::INSTANCE_KIND => decision::CANONICAL_INSTANCE_KIND,
        decision::VOLUME_KIND => decision::CANONICAL_VOLUME_KIND,
        _ => kind,
    }
}

fn retain_compute_edge(edge: &ReferenceOutcome<'_>) -> bool {
    decision::is_compute_resource_kind(edge.from().kind())
        && decision::is_compute_relation(edge.relation())
        && edge_may_target_compute(edge)
}

fn edge_may_target_compute(edge: &ReferenceOutcome<'_>) -> bool {
    match edge.claimed_resolution() {
        Resolution::Resolved(target) => decision::is_compute_resource_kind(target.kind()),
        Resolution::Ambiguous(candidates) => candidates
            .iter()
            .any(|candidate| decision::is_compute_resource_kind(candidate.kind())),
        Resolution::Unresolved => edge
            .target()
            .candidate_kinds()
            .iter()
            .any(|kind| decision::is_compute_resource_kind(kind)),
    }
}

fn relation_is_configured(
    edge: &ReferenceOutcome<'_>,
    links: &[ConfiguredComputeLink<'_>],
) -> bool {
    match edge.claimed_resolution() {
        Resolution::Resolved(target) => {
            catalog_admits(links, edge.from().kind(), edge.relation(), target.kind())
        }
        Resolution::Ambiguous(candidates) => candidates.iter().any(|target| {
            catalog_admits(links, edge.from().kind(), edge.relation(), target.kind())
        }),
        Resolution::Unresolved => edge
            .target()
            .candidate_kinds()
            .iter()
            .any(|kind| catalog_admits(links, edge.from().kind(), edge.relation(), kind)),
    }
}

fn attachment_resolution<'a>(
    edge: &'a ReferenceOutcome<'a>,
    target: &Endpoint<'a>,
    relation_configured: bool,
) -> ComputeLinkResolution<'a> {
    if !decision::is_compute_attachment_claim(edge.relation(), edge.from().kind(), target.kind()) {
        return ComputeLinkResolution::InvalidAttachment(AttachmentIssue::EndpointKinds);
    }
    if !decision::same_scope(
        edge.from().account(),
        edge.from().region(),
        target.account(),
        target.region(),
    ) {
        return ComputeLinkResolution::InvalidAttachment(AttachmentIssue::CrossScope);
    }
    if !relation_configured {
        return ComputeLinkResolution::UnconfiguredRelation;
    }
    match edge.edge() {
        Some(verified) => ComputeLinkResolution::Verified(verified),
        None => ComputeLinkResolution::Unverified,
    }
}

fn verified_or_unverified<'a>(edge: &'a ReferenceOutcome<'a>) -> ComputeLinkResolution<'a> {
    match edge.edge() {
        Some(verified) => ComputeLinkResolution::Verified(verified),
        None => ComputeLinkResolution::Unverified,
    }
}

fn dependency_resolution<'a>(
    edge: &'a ReferenceOutcome<'a>,
    relation_configured: bool,
) -> ComputeLinkResolution<'a> {
    if !relation_configured {
        return ComputeLinkResolution::UnconfiguredRelation;
    }
    verified_or_unverified(edge)
}

fn present_link<'a>(
    edge: &'a ReferenceOutcome<'a>,
    relation_configured: bool,
) -> Option<ComputeLinkPresentation<'a>> {
    let relation = match edge.relation() {
        decision::ATTACHMENT_RELATION => ComputeRelation::Attachment,
        decision::DEPENDENCY_RELATION => ComputeRelation::Dependency,
        _ => return None,
    };
    let resolution = match edge.claimed_resolution() {
        Resolution::Resolved(target) if relation == ComputeRelation::Attachment => {
            attachment_resolution(edge, target, relation_configured)
        }
        Resolution::Resolved(_) if relation == ComputeRelation::Dependency => {
            dependency_resolution(edge, relation_configured)
        }
        Resolution::Resolved(_) => verified_or_unverified(edge),
        Resolution::Ambiguous(candidates) => ComputeLinkResolution::Ambiguous(candidates),
        Resolution::Unresolved => ComputeLinkResolution::Unresolved,
    };
    Some(ComputeLinkPresentation {
        outcome: edge,
        relation,
        resolution,
    })
}
