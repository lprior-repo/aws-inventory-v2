//! VPC topology projection: a VPC-centric view of the canonical snapshot graph.
//!
//! Membership and routing evidence stays fail-closed: only verified topology
//! relations between observed resources are projected, and route facts carry
//! partial coverage because route tables never assert exhaustive routes.

#[path = "vpc/decision.rs"]
mod decision;

#[path = "vpc/decision_core.rs"]
mod decision_core;

#[path = "vpc/route_facts.rs"]
mod route_facts;
#[cfg(test)]
#[path = "vpc/route_facts_tests.rs"]
mod route_facts_tests;

#[path = "vpc/vpc_view.rs"]
mod view;

pub use route_facts::{
    MAX_ROUTE_ROWS, MainAssociation, RouteCollection, RouteFactReason, RouteFactStatus,
    RouteTableFields, SubnetAssociation, VpcRoute, VpcRouteAssociation, VpcRouteFacts,
};
pub use view::{VpcEdge, VpcError, VpcMembership, VpcPublication, VpcRoutes, VpcTopology};
