#[path = "vpc/decision_core.rs"]
mod decision_core;

#[path = "vpc/route_facts.rs"]
mod route_facts;

#[path = "vpc/vpc_view.rs"]
mod view;

pub use route_facts::{
    MAX_ROUTE_ROWS, MainAssociation, RouteCollection, RouteFactReason, RouteFactStatus,
    RouteTableFields, SubnetAssociation, VpcRoute, VpcRouteAssociation, VpcRouteFacts,
};
pub use view::{VpcEdge, VpcError, VpcMembership, VpcPublication, VpcRoutes, VpcTopology};
