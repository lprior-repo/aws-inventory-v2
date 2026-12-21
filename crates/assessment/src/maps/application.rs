#[path = "application/decision.rs"]
mod decision;

use crate::maps::graph::{CanonicalGraph, SnapshotCoverage};
use crate::ownership::app::{
    AppError, ApplicationEvidenceSource, ApplicationGroup, ApplicationGroupingOutcome,
    ApplicationMatch, ApplicationMember, ApplicationMembershipInput, ApplicationProvenance,
    ApplicationRejection, ApprovedMapping, CatalogCoverage, EvidenceCoverage, ServiceCatalogRef,
    StackRelationship, group_applications,
};
use crate::ownership::u01::OwnershipPolicy;
use crate::ownership::u04::{RepositoryOwnership, resolve_repository_ownership};
use crate::snapshot::s05::{Endpoint, EvidenceEdge, ReferenceOutcome};
use inventory_core::inventory::{EdgeSource, ResourceKey};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplicationViewCoverage {
    Complete,
    Partial,
    Failed,
    Unobserved,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplicationResourceStatus<'a> {
    Grouped(&'a ApplicationGroup),
    OutsideApplicationGroups,
    Indeterminate,
    NotObserved,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApplicationMembershipEdge<'a> {
    group: &'a ApplicationGroup,
    member: &'a ApplicationMember,
}

impl<'a> ApplicationMembershipEdge<'a> {
    pub fn group(&self) -> &'a ApplicationGroup {
        self.group
    }

    pub fn member(&self) -> &'a ApplicationMember {
        self.member
    }

    pub fn resource(&self) -> &'a ResourceKey {
        self.member.resource()
    }

    pub fn provenance(&self) -> &'a ApplicationProvenance {
        self.member.provenance()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplicationDependencyStatus {
    Verified,
    VerifiedButNotProjected,
    Unresolved,
    Ambiguous,
    UnverifiedClaim,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApplicationDependencyEdge<'a> {
    edge: EvidenceEdge<'a>,
}

impl<'a> ApplicationDependencyEdge<'a> {
    pub fn from(&self) -> Endpoint<'a> {
        self.edge.from()
    }

    pub fn to(&self) -> Endpoint<'a> {
        self.edge.to()
    }

    pub fn relation(&self) -> &'a str {
        self.edge.relation()
    }

    pub fn provenance(&self) -> EdgeSource {
        self.edge.provenance()
    }

    pub fn evidence_keys(&self) -> &'a [&'a str] {
        self.edge.evidence_keys()
    }
}

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ApplicationViewError {
    #[error(transparent)]
    Grouping(#[from] AppError),
    #[error(
        "application membership evidence references a resource outside the canonical graph: {0:?}"
    )]
    ResourceOutsideGraph(ResourceKey),
    #[error("complete application membership evidence omits canonical graph resource: {0:?}")]
    MissingInput(ResourceKey),
}

pub struct ApplicationView<'graph, 'data> {
    graph: &'graph CanonicalGraph<'data>,
    grouping: ApplicationGroupingOutcome,
    membership_coverage: SnapshotCoverage,
}

impl<'graph, 'data> ApplicationView<'graph, 'data> {
    pub fn from_inputs(
        graph: &'graph CanonicalGraph<'data>,
        inputs: &[ApplicationMembershipInput],
        membership_coverage: SnapshotCoverage,
        catalog: &ServiceCatalogRef,
        mappings: &[ApprovedMapping],
        stacks: &[StackRelationship],
        policy: &OwnershipPolicy,
    ) -> Result<Self, ApplicationViewError> {
        Self::validate_inputs(graph, inputs)?;
        let grouping = group_applications(inputs, catalog, mappings, stacks, policy)?;
        Self::from_grouping(graph, membership_coverage, grouping)
    }

    fn validate_inputs(
        graph: &CanonicalGraph<'_>,
        inputs: &[ApplicationMembershipInput],
    ) -> Result<(), ApplicationViewError> {
        for input in inputs {
            if graph
                .nodes()
                .binary_search_by(|node| (*node).cmp(input.resource()))
                .is_err()
            {
                return Err(ApplicationViewError::ResourceOutsideGraph(
                    input.resource().clone(),
                ));
            }
        }
        Ok(())
    }

    fn from_grouping(
        graph: &'graph CanonicalGraph<'data>,
        membership_coverage: SnapshotCoverage,
        grouping: ApplicationGroupingOutcome,
    ) -> Result<Self, ApplicationViewError> {
        Self::validate_grouping(graph, &grouping, membership_coverage)?;
        Ok(Self {
            graph,
            grouping,
            membership_coverage,
        })
    }

    fn validate_grouping(
        graph: &CanonicalGraph<'_>,
        grouping: &ApplicationGroupingOutcome,
        membership_coverage: SnapshotCoverage,
    ) -> Result<(), ApplicationViewError> {
        for resource in grouping.evaluated_resources() {
            if graph
                .nodes()
                .binary_search_by(|node| (*node).cmp(resource))
                .is_err()
            {
                return Err(ApplicationViewError::ResourceOutsideGraph(resource.clone()));
            }
        }
        if membership_coverage == SnapshotCoverage::Complete {
            for resource in graph.nodes() {
                if !grouping
                    .evaluated_resources()
                    .iter()
                    .any(|evaluated| evaluated == *resource)
                {
                    return Err(ApplicationViewError::MissingInput((*resource).clone()));
                }
            }
        }
        Ok(())
    }

    pub fn graph(&self) -> &CanonicalGraph<'data> {
        self.graph
    }

    pub fn grouping(&self) -> &ApplicationGroupingOutcome {
        &self.grouping
    }

    pub fn groups(&self) -> &[ApplicationGroup] {
        self.grouping.groups()
    }

    /// Returns `None` outside the graph, for unevaluated resources, or when
    /// conflicting membership evidence prevents an ownership decision. An
    /// evaluated resource with ambiguous contextual evidence returns `Some(Unknown)`.
    pub fn repository_ownership_for<'view>(
        &'view self,
        resource: &ResourceKey,
        tag_application: Option<&'view str>,
        author: Option<&'view str>,
    ) -> Option<RepositoryOwnership<'view>> {
        if self
            .graph
            .nodes()
            .binary_search_by(|node| (*node).cmp(resource))
            .is_err()
            || self
                .grouping
                .evaluated_resources()
                .binary_search(resource)
                .is_err()
            || (self.grouping.group_for(resource).is_none()
                && self
                    .grouping
                    .rejected()
                    .iter()
                    .any(|rejection| match rejection {
                        ApplicationRejection::ConflictingCatalogDeclaration {
                            resource: conflicted,
                            ..
                        }
                        | ApplicationRejection::ConflictingMembershipCandidates {
                            resource: conflicted,
                            ..
                        } => conflicted == resource,
                        ApplicationRejection::ConflictingServiceMembership {
                            resources, ..
                        } => resources.iter().any(|conflicted| conflicted == resource),
                        _ => false,
                    }))
        {
            return None;
        }
        Some(resolve_repository_ownership(
            &self.grouping,
            resource,
            tag_application,
            author,
        ))
    }

    pub fn membership_edges(&self) -> impl Iterator<Item = ApplicationMembershipEdge<'_>> + '_ {
        self.grouping.groups().iter().flat_map(|group| {
            group
                .members()
                .iter()
                .map(move |member| ApplicationMembershipEdge { group, member })
        })
    }

    pub fn dependencies(&self) -> impl Iterator<Item = ApplicationDependency<'_, 'data>> + '_ {
        self.graph
            .edges()
            .iter()
            .map(|outcome| ApplicationDependency {
                verified: verified_dependency(outcome),
                outcome,
            })
    }

    pub fn dependency_edges(&self) -> impl Iterator<Item = ApplicationDependencyEdge<'_>> + '_ {
        self.graph
            .edges()
            .iter()
            .filter_map(|outcome| verified_dependency(outcome))
    }

    pub fn has_evidence_gaps_for(&self, resource: &ResourceKey) -> bool {
        self.grouping
            .evidence_gaps()
            .iter()
            .any(|gap| gap.resource() == resource)
    }

    pub fn status_for(&self, resource: &ResourceKey) -> Option<ApplicationResourceStatus<'_>> {
        if self
            .graph
            .nodes()
            .binary_search_by(|node| (*node).cmp(resource))
            .is_err()
        {
            return None;
        }
        let group = self.group_for(resource);
        if let Some(group) = group {
            return Some(ApplicationResourceStatus::Grouped(group));
        }
        let observed = self
            .grouping
            .evaluated_resources()
            .binary_search(resource)
            .is_ok();
        let has_gap = self.has_evidence_gaps_for(resource);
        let has_rejection = self
            .grouping
            .rejected()
            .iter()
            .any(|rejection| rejection_blocks_nonmembership(rejection, resource));
        let unresolved = matches!(
            self.grouping.classify_members(resource, resource),
            ApplicationMatch::Unresolved { .. } | ApplicationMatch::SimilarNameOnly
        );
        if !observed {
            return Some(ApplicationResourceStatus::NotObserved);
        }
        if unresolved {
            return Some(ApplicationResourceStatus::Indeterminate);
        }
        if decision::known_outside_group(
            self.graph.coverage() == SnapshotCoverage::Complete
                && self.membership_coverage == SnapshotCoverage::Complete
                && *self.grouping.catalog_coverage() == CatalogCoverage::Complete,
            observed,
            has_gap,
            has_rejection,
        ) {
            Some(ApplicationResourceStatus::OutsideApplicationGroups)
        } else {
            Some(ApplicationResourceStatus::Indeterminate)
        }
    }

    pub fn resource_statuses(
        &self,
    ) -> impl Iterator<Item = (&ResourceKey, ApplicationResourceStatus<'_>)> + '_ {
        self.graph
            .nodes()
            .iter()
            .filter_map(move |resource| self.status_for(resource).map(|status| (*resource, status)))
    }

    pub fn nonmembers(
        &self,
    ) -> impl Iterator<Item = (&ResourceKey, ApplicationResourceStatus<'_>)> + '_ {
        self.graph.nodes().iter().filter_map(move |resource| {
            self.status_for(resource).and_then(|status| match status {
                ApplicationResourceStatus::Grouped(_) => None,
                other => Some((*resource, other)),
            })
        })
    }

    pub fn coverage(&self) -> ApplicationViewCoverage {
        let gaps = self.grouping.evidence_gaps();
        if self.graph.coverage() == SnapshotCoverage::Failed
            || self.membership_coverage == SnapshotCoverage::Failed
            || *self.grouping.catalog_coverage() == CatalogCoverage::Failed
            || gaps
                .iter()
                .any(|gap| gap.coverage() == EvidenceCoverage::Failed)
        {
            return ApplicationViewCoverage::Failed;
        }
        if self.membership_coverage == SnapshotCoverage::Unobserved
            || *self.grouping.catalog_coverage() == CatalogCoverage::Unobserved
            || gaps
                .iter()
                .any(|gap| gap.coverage() == EvidenceCoverage::Unobserved)
        {
            return ApplicationViewCoverage::Unobserved;
        }
        if self.graph.coverage() != SnapshotCoverage::Complete
            || self.membership_coverage != SnapshotCoverage::Complete
            || *self.grouping.catalog_coverage() != CatalogCoverage::Complete
            || gaps
                .iter()
                .any(|gap| gap.coverage() == EvidenceCoverage::Partial)
        {
            return ApplicationViewCoverage::Partial;
        }
        if self.graph.nodes().iter().all(|resource| {
            matches!(
                self.status_for(resource),
                Some(
                    ApplicationResourceStatus::Grouped(_)
                        | ApplicationResourceStatus::OutsideApplicationGroups
                )
            )
        }) {
            ApplicationViewCoverage::Complete
        } else {
            ApplicationViewCoverage::Partial
        }
    }

    pub fn membership_coverage(&self) -> SnapshotCoverage {
        self.membership_coverage
    }

    pub fn catalog_coverage(&self) -> CatalogCoverage {
        *self.grouping.catalog_coverage()
    }

    pub fn evidence_coverage(&self, source: ApplicationEvidenceSource) -> EvidenceCoverage {
        match source {
            ApplicationEvidenceSource::ServiceCatalog => match *self.grouping.catalog_coverage() {
                CatalogCoverage::Complete => EvidenceCoverage::Complete,
                CatalogCoverage::Partial => EvidenceCoverage::Partial,
                CatalogCoverage::Failed => EvidenceCoverage::Failed,
                CatalogCoverage::Unobserved => EvidenceCoverage::Unobserved,
            },
            ApplicationEvidenceSource::ApprovedTagMapping
            | ApplicationEvidenceSource::StackRelationship => self
                .grouping
                .evidence_gaps()
                .iter()
                .filter(|gap| gap.source() == source)
                .fold(
                    snapshot_evidence_coverage(self.membership_coverage),
                    |current, gap| merge_coverage(current, gap.coverage()),
                ),
        }
    }

    fn group_for(&self, resource: &ResourceKey) -> Option<&ApplicationGroup> {
        self.grouping.group_for(resource)
    }
}

fn snapshot_evidence_coverage(coverage: SnapshotCoverage) -> EvidenceCoverage {
    match coverage {
        SnapshotCoverage::Complete => EvidenceCoverage::Complete,
        SnapshotCoverage::Partial => EvidenceCoverage::Partial,
        SnapshotCoverage::Failed => EvidenceCoverage::Failed,
        SnapshotCoverage::Unobserved => EvidenceCoverage::Unobserved,
    }
}

fn merge_coverage(current: EvidenceCoverage, next: EvidenceCoverage) -> EvidenceCoverage {
    match (current, next) {
        (EvidenceCoverage::Failed, _) | (_, EvidenceCoverage::Failed) => EvidenceCoverage::Failed,
        (EvidenceCoverage::Unobserved, _) | (_, EvidenceCoverage::Unobserved) => {
            EvidenceCoverage::Unobserved
        }
        (EvidenceCoverage::Partial, _) | (_, EvidenceCoverage::Partial) => {
            EvidenceCoverage::Partial
        }
        _ => EvidenceCoverage::Complete,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApplicationDependency<'edge, 'data> {
    outcome: &'edge ReferenceOutcome<'data>,
    verified: Option<ApplicationDependencyEdge<'edge>>,
}

impl<'edge, 'data> ApplicationDependency<'edge, 'data> {
    pub fn status(&self) -> ApplicationDependencyStatus {
        match self.outcome.resolution() {
            crate::snapshot::s05::ResolutionStatus::Unresolved => {
                ApplicationDependencyStatus::Unresolved
            }
            crate::snapshot::s05::ResolutionStatus::VerifiedAmbiguous => {
                ApplicationDependencyStatus::Ambiguous
            }
            crate::snapshot::s05::ResolutionStatus::UnverifiedClaim => {
                ApplicationDependencyStatus::UnverifiedClaim
            }
            crate::snapshot::s05::ResolutionStatus::VerifiedResolved => {
                if self.verified.is_some() {
                    ApplicationDependencyStatus::Verified
                } else {
                    ApplicationDependencyStatus::VerifiedButNotProjected
                }
            }
        }
    }

    pub fn edge(&self) -> Option<ApplicationDependencyEdge<'edge>> {
        self.verified
    }

    pub fn source(&self) -> Endpoint<'edge> {
        self.outcome.from()
    }
    pub fn target(&self) -> &crate::snapshot::s05::Reference<'data> {
        self.outcome.target()
    }

    pub fn claimed_resolution(&self) -> &crate::snapshot::s05::Resolution<'data> {
        self.outcome.claimed_resolution()
    }

    pub fn relation(&self) -> &'edge str {
        self.outcome.relation()
    }

    pub fn provenance(&self) -> EdgeSource {
        self.outcome.provenance()
    }

    pub fn evidence_keys(&self) -> &[&'data str] {
        self.outcome.evidence_keys()
    }
}

fn verified_dependency<'edge, 'data>(
    outcome: &'edge ReferenceOutcome<'data>,
) -> Option<ApplicationDependencyEdge<'edge>> {
    outcome
        .edge()
        .map(|edge| ApplicationDependencyEdge { edge })
}

fn rejection_blocks_nonmembership(
    rejection: &ApplicationRejection,
    resource: &ResourceKey,
) -> bool {
    match rejection {
        ApplicationRejection::SimilarNameOnly { .. } => false,
        ApplicationRejection::UnverifiedMapping {
            resource: rejected, ..
        }
        | ApplicationRejection::UnverifiedStackRelation {
            resource: rejected, ..
        }
        | ApplicationRejection::UndeclaredCatalogEntry {
            resource: rejected, ..
        }
        | ApplicationRejection::ConflictingCatalogDeclaration {
            resource: rejected, ..
        }
        | ApplicationRejection::ConflictingMembershipCandidates {
            resource: rejected, ..
        } => rejected == resource,
        ApplicationRejection::ConflictingServiceMembership { resources, .. } => {
            resources.iter().any(|rejected| rejected == resource)
        }
    }
}
