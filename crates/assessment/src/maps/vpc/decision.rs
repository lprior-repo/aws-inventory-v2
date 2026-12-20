//! Decision vocabulary for the VPC topology projection.
//!
//! These items are exercised through the typed decision core, the topology
//! view and their tests; the label tables keep relation and kind spellings in
//! one place for evidence produced at the maps boundary.

pub(crate) const VPC_KIND: &str = "AWS::EC2::VPC";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum VpcRelation {
    InVpc,
    AssociatedWith,
    InSubnet,
    UsesNetworkInterface,
    UsesRouteTable,
}

impl VpcRelation {
    pub(crate) const ALL: [Self; 5] = [
        Self::InVpc,
        Self::AssociatedWith,
        Self::InSubnet,
        Self::UsesNetworkInterface,
        Self::UsesRouteTable,
    ];

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::InVpc => "IN_VPC",
            Self::AssociatedWith => "ASSOCIATED_WITH",
            Self::InSubnet => "IN_SUBNET",
            Self::UsesNetworkInterface => "USES_NETWORK_INTERFACE",
            Self::UsesRouteTable => "USES_ROUTE_TABLE",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum VpcKind {
    Vpc,
    Subnet,
    RouteTable,
    NetworkInterface,
    NatGateway,
}

impl VpcKind {
    pub(crate) const ALL: [Self; 5] = [
        Self::Vpc,
        Self::Subnet,
        Self::RouteTable,
        Self::NetworkInterface,
        Self::NatGateway,
    ];

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Vpc => "aws::ec2::vpc",
            Self::Subnet => "aws::ec2::subnet",
            Self::RouteTable => "aws::ec2::route_table",
            Self::NetworkInterface => "aws::ec2::network_interface",
            Self::NatGateway => "aws::ec2::nat_gateway",
        }
    }
}
