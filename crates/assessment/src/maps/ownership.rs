#[path = "ownership/decision.rs"]
mod decision;

use crate::evidence::fact::Finding;
use crate::maps::graph::{CanonicalGraph, GraphError, SnapshotCoverage, SnapshotEvidence};
use crate::snapshot::s05::ReferenceOutcome;
use inventory_core::inventory::{AccountId, EdgeSource, ResourceKey};
use std::cmp::Ordering;

pub use decision::{MAX_OWNERSHIP_EVIDENCE, OwnershipStatus};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnershipEvidence<'a> {
    Resolved {
        resource: &'a ResourceKey,
        owner: &'a AccountId,
        source: EdgeSource,
    },
    Unresolved {
        resource: &'a ResourceKey,
        source: EdgeSource,
    },
    Owner {
        owner: &'a AccountId,
        source: EdgeSource,
    },
}

#[derive(Debug, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum OwnershipError {
    #[error(transparent)]
    Graph(#[from] GraphError),
    #[error("ownership evidence has {actual} rows; limit is {limit}")]
    EvidenceLimitExceeded { actual: usize, limit: usize },
    #[error("ownership evidence refers to a resource outside the graph: {0:?}")]
    ResourceNotInGraph(ResourceKey),
    #[error("resource has duplicate ownership evidence: {0:?}")]
    DuplicateResourceEvidence(ResourceKey),
    #[error("ownership projection allocation failed")]
    Allocation,
    #[error("positive owner evidence could not be assigned to an owner group")]
    OwnerGroupingInvariant,
}

#[derive(Debug, PartialEq)]
pub struct OwnerGroup<'a> {
    owner: &'a AccountId,
    resources: Vec<&'a ResourceKey>,
    evidence: Vec<&'a OwnershipEvidence<'a>>,
}

impl<'a> OwnerGroup<'a> {
    pub fn owner(&self) -> &AccountId {
        self.owner
    }

    pub fn status(&self) -> OwnershipStatus {
        decision::resource_owner_status(!self.resources.is_empty(), true)
    }

    pub fn resources(&self) -> &[&'a ResourceKey] {
        &self.resources
    }

    pub fn evidence(&self) -> &[&'a OwnershipEvidence<'a>] {
        &self.evidence
    }
}

#[derive(Debug, PartialEq)]
pub struct UnresolvedOwnerGroup<'a> {
    resources: Vec<&'a ResourceKey>,
    evidence: Vec<&'a OwnershipEvidence<'a>>,
}

impl<'a> UnresolvedOwnerGroup<'a> {
    pub fn status(&self) -> OwnershipStatus {
        decision::resource_owner_status(false, false)
    }

    pub fn resources(&self) -> &[&'a ResourceKey] {
        &self.resources
    }

    pub fn evidence(&self) -> &[&'a OwnershipEvidence<'a>] {
        &self.evidence
    }
}

#[derive(Debug, PartialEq)]
pub struct OwnershipView<'a> {
    coverage: SnapshotCoverage,
    nodes: Vec<&'a ResourceKey>,
    owner_groups: Vec<OwnerGroup<'a>>,
    unresolved: UnresolvedOwnerGroup<'a>,
    ownership_evidence: Vec<&'a OwnershipEvidence<'a>>,
    edges: Vec<&'a ReferenceOutcome<'a>>,
    evidence: Vec<&'a Finding>,
}

impl<'a> OwnershipView<'a> {
    pub fn from_snapshot(
        input: &SnapshotEvidence<'a>,
        ownership_evidence: &'a [OwnershipEvidence<'a>],
    ) -> Result<Self, OwnershipError> {
        let graph = CanonicalGraph::from_snapshot(input)?;
        Self::from_graph(&graph, ownership_evidence)
    }

    pub fn from_graph(
        graph: &CanonicalGraph<'a>,
        ownership_evidence: &'a [OwnershipEvidence<'a>],
    ) -> Result<Self, OwnershipError> {
        if !decision::evidence_count_admitted(ownership_evidence.len()) {
            return Err(OwnershipError::EvidenceLimitExceeded {
                actual: ownership_evidence.len(),
                limit: MAX_OWNERSHIP_EVIDENCE,
            });
        }

        let mut resource_evidence = reserve(graph.nodes().len())?;
        resource_evidence.resize(graph.nodes().len(), None);
        let mut owners = reserve(ownership_evidence.len())?;
        for row in ownership_evidence {
            match row {
                OwnershipEvidence::Resolved { resource, .. }
                | OwnershipEvidence::Unresolved { resource, .. } => {
                    let index = resource_index(graph.nodes(), resource)?;
                    assign_resource_evidence(&mut resource_evidence, index, row, resource)?;
                }
                OwnershipEvidence::Owner { .. } => {}
            }
            if let Some(owner) = positive_owner(row) {
                owners.push(owner);
            }
        }

        owners.sort_unstable();
        owners.dedup();
        let mut owner_groups = reserve(owners.len())?;
        owner_groups.extend(owners.into_iter().map(|owner| OwnerGroup {
            owner,
            resources: Vec::new(),
            evidence: Vec::new(),
        }));

        for row in ownership_evidence {
            let Some(owner) = positive_owner(row) else {
                continue;
            };
            let index = owner_group_index(&owner_groups, owner)?;
            let group = owner_groups
                .get_mut(index)
                .ok_or(OwnershipError::OwnerGroupingInvariant)?;
            group
                .evidence
                .try_reserve(1)
                .map_err(|_| OwnershipError::Allocation)?;
            group.evidence.push(row);
        }

        for (node, row) in graph.nodes().iter().zip(&resource_evidence) {
            let Some(OwnershipEvidence::Resolved { owner, source, .. }) = row else {
                continue;
            };
            if decision::resource_group_membership(true, is_positive_source(*source))
                != decision::GroupMembership::OwnerGroup
            {
                continue;
            }
            let index = owner_group_index(&owner_groups, owner)?;
            let group = owner_groups
                .get_mut(index)
                .ok_or(OwnershipError::OwnerGroupingInvariant)?;
            group
                .resources
                .try_reserve(1)
                .map_err(|_| OwnershipError::Allocation)?;
            group.resources.push(*node);
        }
        for group in &mut owner_groups {
            group
                .evidence
                .sort_unstable_by(|left, right| ownership_evidence_order(left, right));
        }

        let (unresolved_resources, unresolved_evidence) =
            unresolved_group(graph.nodes(), &resource_evidence)?;
        let mut retained_ownership_evidence: Vec<&'a OwnershipEvidence<'a>> =
            reserve(ownership_evidence.len())?;
        retained_ownership_evidence.extend(ownership_evidence.iter());
        retained_ownership_evidence
            .sort_unstable_by(|left, right| ownership_evidence_order(left, right));
        let mut nodes = reserve(graph.nodes().len())?;
        nodes.extend(graph.nodes().iter().copied());
        let mut edges = reserve(graph.edges().len())?;
        edges.extend(graph.edges().iter().copied());
        let mut evidence = reserve(graph.evidence().len())?;
        evidence.extend(graph.evidence().iter().copied());

        Ok(Self {
            coverage: graph.coverage(),
            nodes,
            owner_groups,
            unresolved: UnresolvedOwnerGroup {
                resources: unresolved_resources,
                evidence: unresolved_evidence,
            },
            ownership_evidence: retained_ownership_evidence,
            edges,
            evidence,
        })
    }

    pub fn coverage(&self) -> SnapshotCoverage {
        self.coverage
    }

    pub fn nodes(&self) -> &[&'a ResourceKey] {
        &self.nodes
    }

    pub fn owner_groups(&self) -> &[OwnerGroup<'a>] {
        &self.owner_groups
    }

    pub fn unresolved(&self) -> &UnresolvedOwnerGroup<'a> {
        &self.unresolved
    }

    pub fn ownership_evidence(&self) -> &[&'a OwnershipEvidence<'a>] {
        &self.ownership_evidence
    }

    pub fn edges(&self) -> &[&'a ReferenceOutcome<'a>] {
        &self.edges
    }

    pub fn evidence(&self) -> &[&'a Finding] {
        &self.evidence
    }
}

#[derive(Debug, Default)]
pub struct OwnershipPublication<'a> {
    view: Option<OwnershipView<'a>>,
}

impl<'a> OwnershipPublication<'a> {
    pub fn replace(
        &mut self,
        input: &SnapshotEvidence<'a>,
        ownership_evidence: &'a [OwnershipEvidence<'a>],
    ) -> Result<(), OwnershipError> {
        self.view = None;
        let replacement = OwnershipView::from_snapshot(input, ownership_evidence);
        decision::replace_publication(&mut self.view, replacement)
    }

    pub fn get(&self) -> Option<&OwnershipView<'a>> {
        self.view.as_ref()
    }
}

fn reserve<T>(capacity: usize) -> Result<Vec<T>, OwnershipError> {
    let mut rows = Vec::new();
    rows.try_reserve_exact(capacity)
        .map_err(|_| OwnershipError::Allocation)?;
    Ok(rows)
}

fn resource_identity(row: &ResourceKey) -> (&[u8], &[u8], &[u8], &[u8]) {
    (
        row.account.as_str().as_bytes(),
        row.region.as_str().as_bytes(),
        row.kind.as_str().as_bytes(),
        row.id.as_str().as_bytes(),
    )
}

fn resource_index(nodes: &[&ResourceKey], resource: &ResourceKey) -> Result<usize, OwnershipError> {
    nodes
        .binary_search_by(|candidate| {
            resource_identity(candidate).cmp(&resource_identity(resource))
        })
        .map_err(|_| OwnershipError::ResourceNotInGraph(resource.clone()))
}

fn assign_resource_evidence<'a>(
    resource_evidence: &mut [Option<&'a OwnershipEvidence<'a>>],
    index: usize,
    row: &'a OwnershipEvidence<'a>,
    resource: &ResourceKey,
) -> Result<(), OwnershipError> {
    let slot = resource_evidence
        .get_mut(index)
        .ok_or_else(|| OwnershipError::ResourceNotInGraph(resource.clone()))?;
    if slot.is_some() {
        return Err(OwnershipError::DuplicateResourceEvidence(resource.clone()));
    }
    *slot = Some(row);
    Ok(())
}

fn is_positive_source(source: EdgeSource) -> bool {
    decision::retain_owner_group(true, source == EdgeSource::Model)
}

fn positive_owner<'a>(row: &OwnershipEvidence<'a>) -> Option<&'a AccountId> {
    match row {
        OwnershipEvidence::Resolved { owner, source, .. }
        | OwnershipEvidence::Owner { owner, source }
            if is_positive_source(*source) =>
        {
            Some(owner)
        }
        OwnershipEvidence::Resolved { .. }
        | OwnershipEvidence::Owner { .. }
        | OwnershipEvidence::Unresolved { .. } => None,
    }
}

fn owner_group_index(
    groups: &[OwnerGroup<'_>],
    owner: &AccountId,
) -> Result<usize, OwnershipError> {
    groups
        .binary_search_by(|group| group.owner.cmp(owner))
        .map_err(|_| OwnershipError::OwnerGroupingInvariant)
}

fn unresolved_group<'a>(
    nodes: &[&'a ResourceKey],
    resource_evidence: &[Option<&'a OwnershipEvidence<'a>>],
) -> Result<(Vec<&'a ResourceKey>, Vec<&'a OwnershipEvidence<'a>>), OwnershipError> {
    let resource_count = nodes
        .iter()
        .zip(resource_evidence)
        .filter(|(_, row)| is_unknown_resource_evidence(**row))
        .count();
    let evidence_count = resource_evidence
        .iter()
        .filter(|row| row.is_some_and(|evidence| is_unknown_resource_evidence(Some(evidence))))
        .count();
    let mut resources: Vec<&'a ResourceKey> = reserve(resource_count)?;
    for (node, row) in nodes.iter().zip(resource_evidence) {
        if is_unknown_resource_evidence(*row) {
            resources.push(*node);
        }
    }
    let mut evidence: Vec<&'a OwnershipEvidence<'a>> = reserve(evidence_count)?;
    evidence.extend(
        resource_evidence
            .iter()
            .filter_map(|row| *row)
            .filter(|row| is_unknown_resource_evidence(Some(*row))),
    );
    evidence.sort_unstable_by(|left, right| ownership_evidence_order(left, right));
    Ok((resources, evidence))
}

fn is_unknown_resource_evidence(row: Option<&OwnershipEvidence<'_>>) -> bool {
    match row {
        None | Some(OwnershipEvidence::Unresolved { .. }) => true,
        Some(OwnershipEvidence::Resolved { source, .. }) => {
            decision::resource_group_membership(true, is_positive_source(*source))
                == decision::GroupMembership::UnresolvedGroup
        }
        Some(OwnershipEvidence::Owner { .. }) => false,
    }
}

fn ownership_evidence_order(
    left: &OwnershipEvidence<'_>,
    right: &OwnershipEvidence<'_>,
) -> Ordering {
    ownership_evidence_key(left).cmp(&ownership_evidence_key(right))
}

fn ownership_evidence_key<'a>(
    row: &OwnershipEvidence<'a>,
) -> (
    u8,
    Option<&'a ResourceKey>,
    Option<&'a AccountId>,
    &'static str,
) {
    match row {
        OwnershipEvidence::Resolved {
            resource,
            owner,
            source,
        } => (0, Some(resource), Some(owner), source.as_str()),
        OwnershipEvidence::Unresolved { resource, source } => {
            (1, Some(resource), None, source.as_str())
        }
        OwnershipEvidence::Owner { owner, source } => (2, None, Some(owner), source.as_str()),
    }
}
