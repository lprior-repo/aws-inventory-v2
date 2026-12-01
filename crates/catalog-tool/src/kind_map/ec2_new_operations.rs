use crate::kind_map::OperationMapping;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    OperationMapping {
        service: "ec2",
        operation: "DescribeSecondaryNetworkAclAssociations",
        kind: "AWS::ApiOnly::Ec2SecondaryNetworkAclAssociation",
    },
    OperationMapping {
        service: "ec2",
        operation: "DescribeSecondaryNetworkAclEntries",
        kind: "AWS::ApiOnly::Ec2SecondaryNetworkAclEntry",
    },
    OperationMapping {
        service: "ec2",
        operation: "DescribeSecondaryNetworkAcls",
        kind: "AWS::ApiOnly::Ec2SecondaryNetworkAcl",
    },
    OperationMapping {
        service: "ec2",
        operation: "DescribeTransitGatewayNetworkFunctionAttachments",
        kind: "AWS::ApiOnly::Ec2TransitGatewayNetworkFunctionAttachment",
    },
    OperationMapping {
        service: "ec2",
        operation: "DescribeVirtualEdgeNetworkGatewayAllowedAdvertisements",
        kind: "AWS::ApiOnly::Ec2VirtualEdgeNetworkGatewayAllowedAdvertisement",
    },
    OperationMapping {
        service: "ec2",
        operation: "DescribeVirtualEdgeNetworkGatewayRouteTableAssociations",
        kind: "AWS::ApiOnly::Ec2VirtualEdgeNetworkGatewayRouteTableAssociation",
    },
    OperationMapping {
        service: "ec2",
        operation: "DescribeVirtualEdgeNetworkGatewayRouteTableFib",
        kind: "AWS::ApiOnly::Ec2VirtualEdgeNetworkGatewayRoute",
    },
    OperationMapping {
        service: "ec2",
        operation: "DescribeVirtualEdgeNetworkGatewayRouteTableRib",
        kind: "AWS::ApiOnly::Ec2VirtualEdgeNetworkGatewayRoute",
    },
    OperationMapping {
        service: "ec2",
        operation: "DescribeVirtualEdgeNetworkGatewayRouteTables",
        kind: "AWS::ApiOnly::Ec2VirtualEdgeNetworkGatewayRouteTable",
    },
    OperationMapping {
        service: "ec2",
        operation: "DescribeVirtualEdgeNetworkGatewayRoutes",
        kind: "AWS::ApiOnly::Ec2VirtualEdgeNetworkGatewayStaticRoute",
    },
    OperationMapping {
        service: "ec2",
        operation: "DescribeVirtualEdgeNetworkGateways",
        kind: "AWS::ApiOnly::Ec2VirtualEdgeNetworkGateway",
    },
    OperationMapping {
        service: "ec2",
        operation: "DescribeVirtualEdgeNetworkRouteServerPeers",
        kind: "AWS::ApiOnly::Ec2VirtualEdgeNetworkRouteServerPeer",
    },
];
