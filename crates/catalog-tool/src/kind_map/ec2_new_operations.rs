use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "ec2" => {
        "DescribeSecondaryNetworkAclAssociations" => "AWS::ApiOnly::Ec2SecondaryNetworkAclAssociation",
        "DescribeSecondaryNetworkAclEntries" => "AWS::ApiOnly::Ec2SecondaryNetworkAclEntry",
        "DescribeSecondaryNetworkAcls" => "AWS::ApiOnly::Ec2SecondaryNetworkAcl",
        "DescribeTransitGatewayNetworkFunctionAttachments" => "AWS::ApiOnly::Ec2TransitGatewayNetworkFunctionAttachment",
        "DescribeVirtualEdgeNetworkGatewayAllowedAdvertisements" => "AWS::ApiOnly::Ec2VirtualEdgeNetworkGatewayAllowedAdvertisement",
        "DescribeVirtualEdgeNetworkGatewayRouteTableAssociations" => "AWS::ApiOnly::Ec2VirtualEdgeNetworkGatewayRouteTableAssociation",
        "DescribeVirtualEdgeNetworkGatewayRouteTableFib" => "AWS::ApiOnly::Ec2VirtualEdgeNetworkGatewayRoute",
        "DescribeVirtualEdgeNetworkGatewayRouteTableRib" => "AWS::ApiOnly::Ec2VirtualEdgeNetworkGatewayRoute",
        "DescribeVirtualEdgeNetworkGatewayRouteTables" => "AWS::ApiOnly::Ec2VirtualEdgeNetworkGatewayRouteTable",
        "DescribeVirtualEdgeNetworkGatewayRoutes" => "AWS::ApiOnly::Ec2VirtualEdgeNetworkGatewayStaticRoute",
        "DescribeVirtualEdgeNetworkGateways" => "AWS::ApiOnly::Ec2VirtualEdgeNetworkGateway",
        "DescribeVirtualEdgeNetworkRouteServerPeers" => "AWS::ApiOnly::Ec2VirtualEdgeNetworkRouteServerPeer",
    },
];
