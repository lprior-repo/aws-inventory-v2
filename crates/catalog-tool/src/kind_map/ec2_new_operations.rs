use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "ec2" => {
        ApiOnly::Ec2SecondaryNetworkAclAssociation => [DescribeSecondaryNetworkAclAssociations],
        ApiOnly::Ec2SecondaryNetworkAclEntry => [DescribeSecondaryNetworkAclEntries],
        ApiOnly::Ec2SecondaryNetworkAcl => [DescribeSecondaryNetworkAcls],
        ApiOnly::Ec2TransitGatewayNetworkFunctionAttachment => [DescribeTransitGatewayNetworkFunctionAttachments],
        ApiOnly::Ec2VirtualEdgeNetworkGatewayAllowedAdvertisement => [DescribeVirtualEdgeNetworkGatewayAllowedAdvertisements],
        ApiOnly::Ec2VirtualEdgeNetworkGatewayRouteTableAssociation => [DescribeVirtualEdgeNetworkGatewayRouteTableAssociations],
        ApiOnly::Ec2VirtualEdgeNetworkGatewayRoute => [DescribeVirtualEdgeNetworkGatewayRouteTableFib, DescribeVirtualEdgeNetworkGatewayRouteTableRib],
        ApiOnly::Ec2VirtualEdgeNetworkGatewayRouteTable => [DescribeVirtualEdgeNetworkGatewayRouteTables],
        ApiOnly::Ec2VirtualEdgeNetworkGatewayStaticRoute => [DescribeVirtualEdgeNetworkGatewayRoutes],
        ApiOnly::Ec2VirtualEdgeNetworkGateway => [DescribeVirtualEdgeNetworkGateways],
        ApiOnly::Ec2VirtualEdgeNetworkRouteServerPeer => [DescribeVirtualEdgeNetworkRouteServerPeers],
    },
];
