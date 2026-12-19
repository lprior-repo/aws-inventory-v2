#[path = "organization/decision.rs"]
mod decision;

use crate::evidence::fact::Finding;
use crate::maps::graph::{CanonicalGraph, GraphError, SnapshotCoverage, SnapshotEvidence};
use crate::snapshot::s05::{Endpoint, ReferenceOutcome, Resolution};
use inventory_core::inventory::{EdgeSource, ResourceKey};

pub use decision::{
    MAX_ORGANIZATION_EDGES, ORGANIZATION_ACCOUNT_KIND, ORGANIZATION_KIND,
    ORGANIZATION_MEMBERSHIP_RELATION,
};

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum OrganizationError {
    #[error("organization projection allocation failed")]
    Allocation,
    #[error("organization projection invariant failed")]
    ProjectionInvariant,
    #[error(transparent)]
    Graph(#[from] GraphError),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Organization<'a> {
    key: &'a ResourceKey,
    accounts: Vec<&'a ResourceKey>,
}

impl<'a> Organization<'a> {
    pub fn key(&self) -> &'a ResourceKey {
        self.key
    }

    pub fn accounts(&self) -> &[&'a ResourceKey] {
        &self.accounts
    }
}

#[derive(Debug, PartialEq)]
pub struct OrganizationProjection<'a> {
    coverage: SnapshotCoverage,
    nodes: Vec<&'a ResourceKey>,
    edges: Vec<&'a ReferenceOutcome<'a>>,
    evidence: Vec<&'a Finding>,
    owner_coverage: SnapshotCoverage,
    organizations: Vec<Organization<'a>>,
    unassigned: Vec<&'a ResourceKey>,
}

impl<'a> OrganizationProjection<'a> {
    pub fn from_snapshot(input: &SnapshotEvidence<'a>) -> Result<Self, OrganizationError> {
        let graph = CanonicalGraph::from_snapshot(input)?;
        Self::from_graph(&graph)
    }

    pub fn from_graph(graph: &CanonicalGraph<'a>) -> Result<Self, OrganizationError> {
        let mut nodes = reserve_rows(graph.nodes().len())?;
        nodes.extend_from_slice(graph.nodes());
        let mut edges = reserve_rows(graph.edges().len())?;
        edges.extend_from_slice(graph.edges());
        let mut evidence = reserve_rows(graph.evidence().len())?;
        evidence.extend_from_slice(graph.evidence());

        let organization_count = nodes
            .iter()
            .filter(|node| decision::is_organization_kind(node.kind.as_str()))
            .count();
        let mut organizations = reserve_values(organization_count)?;
        organizations.extend(
            nodes
                .iter()
                .copied()
                .filter(|node| decision::is_organization_kind(node.kind.as_str()))
                .map(|key| Organization {
                    key,
                    accounts: Vec::new(),
                }),
        );

        let account_count = nodes
            .iter()
            .filter(|node| decision::is_organization_account_kind(node.kind.as_str()))
            .count();
        let mut member_counts = reserve_values(organizations.len())?;
        member_counts.resize(organizations.len(), 0usize);
        let mut owner_assignments = reserve_values(account_count)?;
        let mut unassigned_count = 0usize;

        for account in nodes
            .iter()
            .copied()
            .filter(|node| decision::is_organization_account_kind(node.kind.as_str()))
        {
            let assignment = resolve_organization(account, &edges, &organizations);
            owner_assignments.push(assignment);
            match assignment.organization_index {
                Some(index) => {
                    let Some(count) = member_counts.get_mut(index) else {
                        return Err(OrganizationError::ProjectionInvariant);
                    };
                    *count = count
                        .checked_add(1)
                        .ok_or(OrganizationError::ProjectionInvariant)?;
                }
                None => {
                    unassigned_count = unassigned_count
                        .checked_add(1)
                        .ok_or(OrganizationError::ProjectionInvariant)?;
                }
            }
        }

        for (organization, count) in organizations.iter_mut().zip(member_counts) {
            organization
                .accounts
                .try_reserve_exact(count)
                .map_err(|_| OrganizationError::Allocation)?;
        }
        let mut unassigned = reserve_values(unassigned_count)?;
        let accounts = nodes.iter().copied().filter(|node| {
            decision::is_organization_account_kind(node.kind.as_str())
        });
        let every_account_assigned = owner_assignments
            .iter()
            .all(|assignment| assignment.organization_index.is_some());
        let every_owner_evidence_admitted = owner_assignments
            .iter()
            .all(|assignment| assignment.evidence_admitted);
        for (account, assignment) in accounts.zip(owner_assignments) {
            match assignment.organization_index {
                Some(index) => {
                    let Some(organization) = organizations.get_mut(index) else {
                        return Err(OrganizationError::ProjectionInvariant);
                    };
                    organization.accounts.push(account);
                }
                None => unassigned.push(account),
            }
        }

        let owner_coverage = if account_count == 0 {
            SnapshotCoverage::Unobserved
        } else if decision::owner_assignment_complete(
            graph.coverage() == SnapshotCoverage::Complete,
            every_account_assigned,
            every_owner_evidence_admitted,
        ) {
            SnapshotCoverage::Complete
        } else {
            SnapshotCoverage::Partial
        };
        Ok(Self {
            coverage: graph.coverage(),
            nodes,
            edges,
            evidence,
            owner_coverage,
            organizations,
            unassigned,
        })
    }

    pub fn coverage(&self) -> SnapshotCoverage {
        self.coverage
    }

    pub fn nodes(&self) -> &[&'a ResourceKey] {
        &self.nodes
    }

    pub fn edges(&self) -> &[&'a ReferenceOutcome<'a>] {
        &self.edges
    }

    pub fn evidence(&self) -> &[&'a Finding] {
        &self.evidence
    }

    pub fn owner_coverage(&self) -> SnapshotCoverage {
        self.owner_coverage
    }

    pub fn organizations(&self) -> &[Organization<'a>] {
        &self.organizations
    }

    pub fn unassigned(&self) -> &[&'a ResourceKey] {
        &self.unassigned
    }
}

#[derive(Debug, Default)]
pub struct OrganizationPublication<'a> {
    projection: Option<OrganizationProjection<'a>>,
}

impl<'a> OrganizationPublication<'a> {
    pub fn replace(&mut self, input: &SnapshotEvidence<'a>) -> Result<(), OrganizationError> {
        self.projection = None;
        self.projection = Some(OrganizationProjection::from_snapshot(input)?);
        Ok(())
    }

    pub fn get(&self) -> Option<&OrganizationProjection<'a>> {
        self.projection.as_ref()
    }
}

#[derive(Clone, Copy)]
struct OwnerAssignment {
    organization_index: Option<usize>,
    evidence_admitted: bool,
}

fn reserve_rows<'a, T>(capacity: usize) -> Result<Vec<&'a T>, OrganizationError> {
    let mut rows = Vec::new();
    rows.try_reserve_exact(capacity)
        .map_err(|_| OrganizationError::Allocation)?;
    Ok(rows)
}

fn reserve_values<T>(capacity: usize) -> Result<Vec<T>, OrganizationError> {
    let mut values = Vec::new();
    values
        .try_reserve_exact(capacity)
        .map_err(|_| OrganizationError::Allocation)?;
    Ok(values)
}

fn resolve_organization(
    account: &ResourceKey,
    edges: &[&ReferenceOutcome<'_>],
    organizations: &[Organization<'_>],
) -> OwnerAssignment {
    let mut owner = None;
    let mut conflict = false;
    let mut evidence_admitted = true;

    for edge in edges {
        let source_matches = same_resource(edge.from(), account);
        let relation_matches = decision::is_organization_membership_relation(edge.relation());
        let (resolved, target_is_organization) = match edge.claimed_resolution() {
            Resolution::Resolved(target) => (
                true,
                decision::is_organization_kind(target.kind())
                    && decision::is_organization_kind(edge.target().kind()),
            ),
            Resolution::Ambiguous(_) | Resolution::Unresolved => (false, false),
        };
        match decision::classify_owner_edge(
            relation_matches,
            source_matches,
            resolved
                && edge.provenance() != EdgeSource::Model
                && edge.evidence_traceable(),
            resolved,
            target_is_organization,
        ) {
            decision::OwnerEdgeDecision::Ignore => {}
            decision::OwnerEdgeDecision::Conflict => conflict = true,
            decision::OwnerEdgeDecision::Unverified => {
                conflict = true;
                evidence_admitted = false;
            }
            decision::OwnerEdgeDecision::Candidate => {
                let Resolution::Resolved(target) = edge.claimed_resolution() else {
                    conflict = true;
                    continue;
                };
                let resolved_index = organizations.binary_search_by(|organization| {
                    (
                        organization.key.account.as_str().as_bytes(),
                        organization.key.region.as_str().as_bytes(),
                        organization.key.kind.as_str().as_bytes(),
                        organization.key.id.as_str().as_bytes(),
                    )
                        .cmp(&(
                            target.account().as_bytes(),
                            target.region().as_bytes(),
                            target.kind().as_bytes(),
                            target.id().as_bytes(),
                        ))
                });
                match (owner, resolved_index) {
                    (None, Ok(index)) => owner = Some(index),
                    (Some(previous), Ok(index)) if previous == index => {}
                    _ => conflict = true,
                }
            }
        }
    }

    OwnerAssignment {
        organization_index: if decision::owner_assignment_admitted(owner.is_some(), conflict) {
            owner
        } else {
            None
        },
        evidence_admitted,
    }
}

fn same_resource(endpoint: Endpoint<'_>, key: &ResourceKey) -> bool {
    endpoint.account() == key.account.as_str()
        && endpoint.region() == key.region.as_str()
        && endpoint.kind() == key.kind.as_str()
        && endpoint.id() == key.id.as_str()
}
