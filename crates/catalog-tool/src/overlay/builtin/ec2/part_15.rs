use super::super::{empty, name, path};
use crate::overlay::{
    Binding, Identity, IdentityBranch, IdentityChoice, IdentityField, IdentityLeaf,
    IdentityPredicate, ItemSelector, NameError, OperationOverlay, OverlayClass, Scope,
};

type Entry = (&'static str, OperationOverlay);

pub(super) fn operations() -> Result<Vec<Entry>, NameError> {
    Ok(vec![
        arn_enumerated(
            "DescribeSecondaryNetworkAclAssociations",
            "SecondaryNetworkAclAssociations",
            "SecondaryNetworkAclAssociationArn",
        )?,
        secondary_network_acl_entries()?,
        arn_enumerated(
            "DescribeSecondaryNetworkAcls",
            "SecondaryNetworkAcls",
            "SecondaryNetworkAclArn",
        )?,
        transit_gateway_network_function_attachments()?,
        virtual_edge_network_gateway_allowed_advertisements()?,
        arn_enumerated(
            "DescribeVirtualEdgeNetworkGatewayRouteTableAssociations",
            "VirtualEdgeNetworkGatewayRouteTableAssociations",
            "VirtualEdgeNetworkGatewayRouteTableAssociationArn",
        )?,
        virtual_edge_network_gateway_route_table("DescribeVirtualEdgeNetworkGatewayRouteTableFib")?,
        virtual_edge_network_gateway_route_table("DescribeVirtualEdgeNetworkGatewayRouteTableRib")?,
        virtual_edge_network_gateway_route_tables()?,
        virtual_edge_network_gateway_routes()?,
        arn_enumerated(
            "DescribeVirtualEdgeNetworkGateways",
            "VirtualEdgeNetworkGateways",
            "VirtualEdgeNetworkGatewayArn",
        )?,
        arn_enumerated(
            "DescribeVirtualEdgeNetworkRouteServerPeers",
            "VirtualEdgeNetworkRouteServerPeers",
            "VirtualEdgeNetworkRouteServerPeerArn",
        )?,
    ])
}

fn arn_enumerated(operation: &'static str, items: &str, arn: &str) -> Result<Entry, NameError> {
    Ok((
        operation,
        OperationOverlay {
            class: Some(OverlayClass::Enumerate),
            scope: Some(Scope::Region),
            items: Some(ItemSelector::parse(items)?),
            tags: Some(path("Tags")?),
            identity: Some(Identity::Arn(path(arn)?)),
            paginator: Some(super::required_next_token()?),
            ..empty()
        },
    ))
}

fn secondary_network_acl_entries() -> Result<Entry, NameError> {
    Ok((
        "DescribeSecondaryNetworkAclEntries",
        OperationOverlay {
            class: Some(OverlayClass::Enumerate),
            scope: Some(Scope::Region),
            items: Some(ItemSelector::parse("SecondaryNetworkAclEntries")?),
            identity: Some(Identity::Key(vec![
                path("SecondaryNetworkAclId")?,
                path("RuleNumber")?,
                path("Direction")?,
            ])),
            paginator: Some(super::required_next_token()?),
            ..empty()
        },
    ))
}

fn transit_gateway_network_function_attachments() -> Result<Entry, NameError> {
    Ok((
        "DescribeTransitGatewayNetworkFunctionAttachments",
        OperationOverlay {
            class: Some(OverlayClass::Enumerate),
            scope: Some(Scope::Region),
            items: Some(ItemSelector::parse(
                "TransitGatewayNetworkFunctionAttachments",
            )?),
            tags: Some(path("Tags")?),
            identity: Some(Identity::Key(vec![path("TransitGatewayAttachmentId")?])),
            paginator: Some(super::required_next_token()?),
            ..empty()
        },
    ))
}

fn virtual_edge_network_gateway_allowed_advertisements() -> Result<Entry, NameError> {
    Ok((
        "DescribeVirtualEdgeNetworkGatewayAllowedAdvertisements",
        OperationOverlay {
            class: Some(OverlayClass::Enumerate),
            scope: Some(Scope::Region),
            items: Some(ItemSelector::parse(
                "VirtualEdgeNetworkGatewayAllowedAdvertisements",
            )?),
            identity: Some(allowed_advertisement_identity()?),
            paginator: Some(super::required_next_token()?),
            ..empty()
        },
    ))
}

fn virtual_edge_network_gateway_route_table(operation: &'static str) -> Result<Entry, NameError> {
    Ok((
        operation,
        OperationOverlay {
            class: Some(OverlayClass::Expand),
            scope: Some(Scope::Region),
            items: Some(ItemSelector::parse("VirtualEdgeNetworkGatewayRoutes")?),
            identity: Some(destination_identity()?),
            paginator: Some(super::required_next_token()?),
            bind: [(
                path("VirtualEdgeNetworkGatewayRouteTableId")?,
                Binding::From {
                    operation: name("DescribeVirtualEdgeNetworkGatewayRouteTables")?,
                    path: path("VirtualEdgeNetworkGatewayRouteTableId")?,
                },
            )]
            .into_iter()
            .collect(),
            ..empty()
        },
    ))
}

fn virtual_edge_network_gateway_route_tables() -> Result<Entry, NameError> {
    Ok((
        "DescribeVirtualEdgeNetworkGatewayRouteTables",
        OperationOverlay {
            class: Some(OverlayClass::Enumerate),
            scope: Some(Scope::Region),
            items: Some(ItemSelector::parse("VirtualEdgeNetworkGatewayRouteTables")?),
            tags: Some(path("Tags")?),
            identity: Some(Identity::Arn(path(
                "VirtualEdgeNetworkGatewayRouteTableArn",
            )?)),
            paginator: Some(super::required_next_token()?),
            ..empty()
        },
    ))
}

fn virtual_edge_network_gateway_routes() -> Result<Entry, NameError> {
    Ok((
        "DescribeVirtualEdgeNetworkGatewayRoutes",
        OperationOverlay {
            class: Some(OverlayClass::Enumerate),
            scope: Some(Scope::Region),
            items: Some(ItemSelector::parse("VirtualEdgeNetworkGatewayRoutes")?),
            identity: Some(static_route_identity()?),
            paginator: Some(super::required_next_token()?),
            ..empty()
        },
    ))
}

fn allowed_advertisement_identity() -> Result<Identity, NameError> {
    Ok(Identity::Choice(IdentityChoice::Discriminated(vec![
        IdentityBranch::new(
            IdentityPredicate::Present(path("Ipv4CidrBlock")?),
            IdentityLeaf::Key(vec![
                path("VirtualEdgeNetworkGatewayId")?,
                path("Ipv4CidrBlock")?,
            ]),
        )?,
        IdentityBranch::new(
            IdentityPredicate::Present(path("Ipv6CidrBlock")?),
            IdentityLeaf::Key(vec![
                path("VirtualEdgeNetworkGatewayId")?,
                path("Ipv6CidrBlock")?,
            ]),
        )?,
    ])))
}

fn destination_identity() -> Result<Identity, NameError> {
    Ok(Identity::Choice(IdentityChoice::Discriminated(vec![
        IdentityBranch::new(
            IdentityPredicate::Present(path("Ipv4DestinationCidrBlock")?),
            IdentityLeaf::Fields(vec![
                IdentityField::Request(path("VirtualEdgeNetworkGatewayRouteTableId")?),
                IdentityField::Selected(path("Ipv4DestinationCidrBlock")?),
            ]),
        )?,
        IdentityBranch::new(
            IdentityPredicate::Present(path("Ipv6DestinationCidrBlock")?),
            IdentityLeaf::Fields(vec![
                IdentityField::Request(path("VirtualEdgeNetworkGatewayRouteTableId")?),
                IdentityField::Selected(path("Ipv6DestinationCidrBlock")?),
            ]),
        )?,
    ])))
}

fn static_route_identity() -> Result<Identity, NameError> {
    Ok(Identity::Choice(IdentityChoice::Discriminated(vec![
        IdentityBranch::new(
            IdentityPredicate::Present(path("Ipv4DestinationCidrBlock")?),
            IdentityLeaf::Key(vec![
                path("VirtualEdgeNetworkGatewayRouteTableId")?,
                path("Ipv4DestinationCidrBlock")?,
            ]),
        )?,
        IdentityBranch::new(
            IdentityPredicate::Present(path("Ipv6DestinationCidrBlock")?),
            IdentityLeaf::Key(vec![
                path("VirtualEdgeNetworkGatewayRouteTableId")?,
                path("Ipv6DestinationCidrBlock")?,
            ]),
        )?,
    ])))
}
