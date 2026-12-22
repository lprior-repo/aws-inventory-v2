use super::decision_core::{
    RouteCoverageDecision, classify_route_coverage, edge_admitted, is_vpc_kind,
    membership_authoritative, projection_admitted, relation_admitted,
};
use super::route_facts::{
    MAX_ROUTE_OBSERVATIONS, MAX_ROUTE_ROWS, MAX_ROUTE_TABLES, RouteFactStatus, RouteTableFields,
    VpcRouteFacts,
};
use std::collections::HashSet;

use crate::maps::graph::{CanonicalGraph, GraphError, SnapshotCoverage, SnapshotEvidence};
use crate::snapshot::s05::{Endpoint, ReferenceOutcome, Resolution, ResolutionStatus};
use crate::snapshot::s18::{CompleteInventory, InventoryMembership, SnapshotError};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::{Observation, ResourceKey};

/// Membership state of a resource inside a VPC publication window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VpcMembership {
    Present,
    Retired,
    Absent,
    Unobserved,
}

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum VpcError {
    #[error("resource is not a canonical VPC")]
    NotVpc,
    #[error("VPC identity is absent from the canonical snapshot")]
    VpcAbsent,
    #[error(transparent)]
    Graph(#[from] GraphError),
    #[error(transparent)]
    Inventory(#[from] SnapshotError),
    #[error("complete inventory does not match the runtime catalog")]
    InventoryCatalogMismatch,
    #[error("route table fact allocation failed")]
    Allocation,
    #[error("route table field resolution failed")]
    RouteFields,
    #[error("route table observation limit exceeded")]
    RouteTableLimitExceeded,
    #[error("route observation scan limit exceeded")]
    RouteObservationLimitExceeded,
}

fn endpoint_observed(graph: &CanonicalGraph<'_>, endpoint: Endpoint<'_>) -> bool {
    graph.contains_endpoint(endpoint)
}

/// Exact endpoint identity: account, region, kind and physical id.
type EndpointIdentity<'s> = (&'s str, &'s str, &'s str, &'s str);

fn endpoint_identity(endpoint: Endpoint<'_>) -> EndpointIdentity<'_> {
    (
        endpoint.account(),
        endpoint.region(),
        endpoint.kind(),
        endpoint.id(),
    )
}

/// The reference target's claimed identity, comparable with a member endpoint
/// exactly as `target_mentions` compares them.
fn target_identity<'s>(outcome: &'s ReferenceOutcome<'_>) -> EndpointIdentity<'s> {
    let target = outcome.target();
    (
        target.account(),
        target.region(),
        target.kind(),
        target.value(),
    )
}

fn endpoint_for_key(key: &ResourceKey) -> Result<Endpoint<'_>, VpcError> {
    Endpoint::new(
        key.account.as_str(),
        key.region.as_str(),
        key.kind.as_str(),
        key.id.as_str(),
    )
    .map_err(|_| GraphError::InvalidEndpoint.into())
}

fn endpoint_matches_key(endpoint: Endpoint<'_>, key: &ResourceKey) -> bool {
    endpoint.account() == key.account.as_str()
        && endpoint.region() == key.region.as_str()
        && endpoint.kind() == key.kind.as_str()
        && endpoint.id() == key.id.as_str()
}

fn same_scope(left: Endpoint<'_>, right: Endpoint<'_>) -> bool {
    left.account() == right.account() && left.region() == right.region()
}

fn contains_endpoint(members: &HashSet<EndpointIdentity<'_>>, sought: Endpoint<'_>) -> bool {
    members.contains(&endpoint_identity(sought))
}

fn push_member<'a>(members: &mut HashSet<EndpointIdentity<'a>>, endpoint: Endpoint<'a>) -> bool {
    members.insert(endpoint_identity(endpoint))
}

fn resolved_endpoint<'a>(outcome: &'a ReferenceOutcome<'a>) -> Option<Endpoint<'a>> {
    match outcome.claimed_resolution() {
        Resolution::Resolved(endpoint) => Some(*endpoint),
        Resolution::Ambiguous(_) | Resolution::Unresolved => None,
    }
}

fn target_mentions(outcome: &ReferenceOutcome<'_>, endpoint: Endpoint<'_>) -> bool {
    let target = outcome.target();
    target.account() == endpoint.account()
        && target.region() == endpoint.region()
        && target.kind() == endpoint.kind()
        && target.value() == endpoint.id()
}

/// A VPC topology relationship projected from canonical graph evidence.
#[derive(Clone, Copy, Debug)]
pub struct VpcEdge<'a> {
    pub from: Endpoint<'a>,
    pub relation: &'a str,
    pub to: Option<Endpoint<'a>>,
    verified: bool,
    outcome: &'a ReferenceOutcome<'a>,
}

impl<'a> VpcEdge<'a> {
    pub fn verified(self) -> bool {
        self.verified
    }

    pub fn outcome(self) -> &'a ReferenceOutcome<'a> {
        self.outcome
    }
}

#[derive(Debug)]
pub struct VpcRoutes<'a> {
    pub coverage: SnapshotCoverage,
    pub facts: Vec<VpcRouteFacts<'a>>,
}

/// VPC-centric view of a canonical snapshot graph.
#[derive(Debug)]
pub struct VpcTopology<'a> {
    graph: CanonicalGraph<'a>,
}

/// Replaces a published topology atomically; every rejected source clears stale state.
#[derive(Debug, Default)]
pub struct VpcPublication<'a> {
    current: Option<VpcTopology<'a>>,
}

impl<'a> VpcPublication<'a> {
    pub fn replace_snapshot(&mut self, input: &SnapshotEvidence<'a>) -> Result<(), VpcError> {
        let replacement = VpcTopology::from_snapshot(input);
        self.current = None;
        self.current = Some(replacement?);
        Ok(())
    }

    pub fn get(&self) -> Option<&VpcTopology<'a>> {
        self.current.as_ref()
    }
}

impl<'a> VpcTopology<'a> {
    pub fn from_snapshot(input: &SnapshotEvidence<'a>) -> Result<Self, VpcError> {
        Ok(Self {
            graph: CanonicalGraph::from_snapshot(input)?,
        })
    }

    pub fn from_inventory(
        catalog: &RuntimeCatalog<'_>,
        inventory: &'a CompleteInventory<'a>,
    ) -> Result<Self, VpcError> {
        if !inventory.catalog_matches(catalog) {
            return Err(VpcError::InventoryCatalogMismatch);
        }
        let references = inventory.active_reference_section()?;
        let input = SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes: inventory.live_resource_keys(),
            edges: references.entries(),
            evidence: &[],
        };
        Self::from_snapshot(&input)
    }

    pub fn coverage(&self) -> SnapshotCoverage {
        self.graph.coverage()
    }

    pub fn nodes(&self) -> &[&'a ResourceKey] {
        self.graph.nodes()
    }

    pub fn edges(&self) -> &[&'a ReferenceOutcome<'a>] {
        self.graph.edges()
    }

    pub fn vpcs(&self) -> impl Iterator<Item = &'a ResourceKey> + '_ {
        self.graph
            .nodes()
            .iter()
            .copied()
            .filter(|resource| is_vpc_kind(resource.kind.as_str()))
    }

    pub fn membership(
        &self,
        inventory: &CompleteInventory<'a>,
        key: &ResourceKey,
    ) -> VpcMembership {
        match inventory.membership(key) {
            InventoryMembership::Present => VpcMembership::Present,
            InventoryMembership::Retired => VpcMembership::Retired,
            InventoryMembership::Absent => {
                let covered =
                    inventory.has_complete_enumeration(&key.account, &key.region, &key.kind);
                if membership_authoritative(true, true, covered) {
                    VpcMembership::Absent
                } else {
                    VpcMembership::Unobserved
                }
            }
            InventoryMembership::Unobserved => VpcMembership::Unobserved,
        }
    }

    pub fn vpc_topology_edges(&self, vpc: &ResourceKey) -> Result<Vec<VpcEdge<'a>>, VpcError> {
        if !is_vpc_kind(vpc.kind.as_str()) {
            return Err(VpcError::NotVpc);
        }
        let endpoint = endpoint_for_key(vpc)?;
        if !self
            .graph
            .nodes()
            .iter()
            .any(|node| endpoint_matches_key(endpoint, node))
        {
            return Err(VpcError::VpcAbsent);
        }
        self.projected_edges(endpoint)
    }

    fn projected_edges(&self, vpc: Endpoint<'_>) -> Result<Vec<VpcEdge<'a>>, VpcError> {
        let edges = self.graph.edges();
        let conflicts = self.vpc_conflicts(vpc)?;
        let mut members = HashSet::new();
        members
            .try_reserve(edges.len().saturating_add(1))
            .map_err(|_| VpcError::Allocation)?;
        push_member(&mut members, vpc);
        for outcome in edges.iter().copied() {
            if self.is_admitted(outcome, vpc, &conflicts)
                && endpoint_observed(&self.graph, outcome.from())
                && target_mentions(outcome, vpc)
                && !contains_endpoint(&conflicts, outcome.from())
            {
                push_member(&mut members, outcome.from());
            }
        }
        self.expand_members(vpc, &conflicts, &mut members);
        self.collect_projection(vpc, &conflicts, &members)
    }

    fn expand_members<'m>(
        &self,
        vpc: Endpoint<'_>,
        conflicts: &HashSet<EndpointIdentity<'_>>,
        members: &mut HashSet<EndpointIdentity<'m>>,
    ) where
        'a: 'm,
    {
        for _ in 0..self.graph.edges().len() {
            let mut changed = false;
            for outcome in self.graph.edges().iter().copied() {
                if !self.is_admitted(outcome, vpc, conflicts)
                    || !endpoint_observed(&self.graph, outcome.from())
                {
                    continue;
                }
                let Some(target) = resolved_endpoint(outcome) else {
                    continue;
                };
                if contains_endpoint(members, target) {
                    changed |= push_member(members, outcome.from());
                }
                if contains_endpoint(members, outcome.from())
                    && !contains_endpoint(conflicts, target)
                {
                    changed |= push_member(members, target);
                }
            }
            if !changed {
                break;
            }
        }
    }

    fn collect_projection(
        &self,
        vpc: Endpoint<'_>,
        conflicts: &HashSet<EndpointIdentity<'_>>,
        members: &HashSet<EndpointIdentity<'_>>,
    ) -> Result<Vec<VpcEdge<'a>>, VpcError> {
        let edges = self.graph.edges();
        let mut projected = Vec::new();
        projected
            .try_reserve_exact(edges.len())
            .map_err(|_| VpcError::Allocation)?;
        for outcome in edges.iter().copied() {
            if !relation_admitted(
                outcome.relation(),
                outcome.from().kind(),
                outcome.target().kind(),
            ) || !same_scope(outcome.from(), vpc)
            {
                continue;
            }
            let from_member = endpoint_observed(&self.graph, outcome.from())
                && contains_endpoint(members, outcome.from());
            let target_member = resolved_endpoint(outcome)
                .is_some_and(|target| contains_endpoint(members, target))
                || members.contains(&target_identity(outcome));
            let verified = outcome.resolution() == ResolutionStatus::VerifiedResolved;
            let crosses_vpc = contains_endpoint(conflicts, outcome.from());
            let endpoint_evidence_admissible = verified
                && endpoint_observed(&self.graph, outcome.from())
                && resolved_endpoint(outcome)
                    .is_some_and(|target| endpoint_observed(&self.graph, target));
            if projection_admitted(
                relation_admitted(
                    outcome.relation(),
                    outcome.from().kind(),
                    outcome.target().kind(),
                ),
                from_member,
                target_member,
                endpoint_evidence_admissible,
                crosses_vpc,
            ) {
                projected.push(VpcEdge {
                    from: outcome.from(),
                    relation: outcome.relation(),
                    to: resolved_endpoint(outcome),
                    verified,
                    outcome,
                });
            }
        }
        Ok(projected)
    }

    fn is_admitted(
        &self,
        outcome: &ReferenceOutcome<'_>,
        vpc: Endpoint<'_>,
        conflicts: &HashSet<EndpointIdentity<'_>>,
    ) -> bool {
        edge_admitted(
            endpoint_observed(&self.graph, outcome.from()),
            resolved_endpoint(outcome).is_some_and(|target| {
                endpoint_observed(&self.graph, target) && same_scope(target, vpc)
            }),
            outcome.resolution() == ResolutionStatus::VerifiedResolved
                && relation_admitted(
                    outcome.relation(),
                    outcome.from().kind(),
                    outcome.target().kind(),
                )
                && endpoint_observed(&self.graph, outcome.from())
                && same_scope(outcome.from(), vpc),
            contains_endpoint(conflicts, outcome.from()),
        )
    }

    /// Resources with a verified IN_VPC claim to a VPC other than `vpc`,
    /// computed once per projection instead of rescanning every edge per query.
    fn vpc_conflicts(&self, vpc: Endpoint<'_>) -> Result<HashSet<EndpointIdentity<'a>>, VpcError> {
        let mut conflicts = HashSet::new();
        for outcome in self.graph.edges().iter().copied() {
            if outcome.resolution() == ResolutionStatus::VerifiedResolved
                && outcome.relation() == "IN_VPC"
                && !target_mentions(outcome, vpc)
            {
                conflicts.try_reserve(1).map_err(|_| VpcError::Allocation)?;
                conflicts.insert(endpoint_identity(outcome.from()));
            }
        }
        Ok(conflicts)
    }

    pub fn vpc_routes(
        &self,
        catalog: &RuntimeCatalog<'_>,
        vpc: &ResourceKey,
        observations: impl Iterator<Item = &'a Observation>,
    ) -> Result<VpcRoutes<'a>, VpcError> {
        if !is_vpc_kind(vpc.kind.as_str()) {
            return Err(VpcError::NotVpc);
        }
        if !endpoint_observed(&self.graph, endpoint_for_key(vpc)?) {
            return Err(VpcError::VpcAbsent);
        }
        let fields =
            RouteTableFields::resolve(catalog.catalog()).map_err(|_| VpcError::RouteFields)?;
        let mut budget = MAX_ROUTE_ROWS;
        let mut facts = Vec::new();
        facts
            .try_reserve_exact(observations.size_hint().0.min(MAX_ROUTE_TABLES))
            .map_err(|_| VpcError::Allocation)?;
        let mut has_route_evidence = false;
        let mut observation_count = 0usize;
        let mut table_count = 0usize;
        for observation in observations {
            observation_count = observation_count
                .checked_add(1)
                .filter(|count| *count <= MAX_ROUTE_OBSERVATIONS)
                .ok_or(VpcError::RouteObservationLimitExceeded)?;
            if observation.key().kind.as_str() != "AWS::EC2::RouteTable" {
                continue;
            }
            table_count = table_count
                .checked_add(1)
                .filter(|count| *count <= MAX_ROUTE_TABLES)
                .ok_or(VpcError::RouteTableLimitExceeded)?;
            if facts.len() == facts.capacity() {
                facts.try_reserve(1).map_err(|_| VpcError::Allocation)?;
            }
            let selected_vpc_id = if observation.key().account == vpc.account
                && observation.key().region == vpc.region
            {
                vpc.id.as_str()
            } else {
                ""
            };
            let (associations_collection, routes_collection, status) =
                fields.parse(observation, selected_vpc_id, &mut budget);
            has_route_evidence |= matches!(status, RouteFactStatus::Observed { .. });
            facts.push(super::route_facts::VpcRouteFacts {
                source: observation,
                associations_collection,
                routes_collection,
                status,
            });
        }
        let coverage = match classify_route_coverage(has_route_evidence) {
            RouteCoverageDecision::Unobserved => SnapshotCoverage::Unobserved,
            RouteCoverageDecision::Partial => SnapshotCoverage::Partial,
        };
        Ok(VpcRoutes { coverage, facts })
    }
}

#[cfg(test)]
mod projection_tests {
    use super::*;
    use crate::snapshot::s05::Reference;
    use inventory_core::catalog::runtime::RelationTargetMode;
    use inventory_core::inventory::{AccountId, EdgeSource, Kind, Region, ResourceId};

    fn key(account: &str, region: &str, kind: &str, id: &str) -> ResourceKey {
        ResourceKey {
            account: AccountId::parse(account).expect("account"),
            region: Region::parse(region).expect("region"),
            kind: Kind::parse(kind).expect("kind"),
            id: ResourceId::parse(id).expect("id"),
        }
    }

    fn endpoint_of(
        account: &'static str,
        region: &'static str,
        kind: &'static str,
        id: &'static str,
    ) -> Endpoint<'static> {
        Endpoint::new(account, region, kind, id).expect("endpoint")
    }

    #[test]
    fn endpoint_matches_key_requires_all_four_axes() {
        let key = key("123456789012", "us-east-1", "AWS::EC2::VPC", "vpc-1");
        assert!(endpoint_matches_key(
            endpoint_of("123456789012", "us-east-1", "AWS::EC2::VPC", "vpc-1"),
            &key,
        ));
        assert!(!endpoint_matches_key(
            endpoint_of("123456789012", "us-east-1", "AWS::EC2::Subnet", "vpc-1"),
            &key,
        ));
    }

    #[test]
    fn projected_edge_keeps_unverified_claims_explicit() {
        let from = endpoint_of("123456789012", "us-east-1", "AWS::EC2::Subnet", "subnet-1");
        let reference = Reference::new(
            "123456789012",
            "us-east-1",
            "AWS::EC2::VPC",
            RelationTargetMode::CanonicalId,
            &[],
            "vpc-1",
            &["AWS::EC2::VPC"],
        )
        .expect("reference");
        let outcome = ReferenceOutcome::unresolved(
            from,
            "IN_VPC",
            EdgeSource::ReviewedRule,
            reference,
            &["rule-1"],
        )
        .expect("unresolved reference");
        assert_eq!(outcome.relation(), "IN_VPC");
        assert!(matches!(
            outcome.claimed_resolution(),
            Resolution::Unresolved
        ));
        assert_ne!(outcome.resolution(), ResolutionStatus::VerifiedResolved);
    }
}
