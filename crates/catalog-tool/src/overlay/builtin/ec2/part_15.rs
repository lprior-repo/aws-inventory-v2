use super::super::{empty, name, path};
use crate::overlay::{
    Binding, Identity, IdentityBranch, IdentityChoice, IdentityLeaf, IdentityPredicate,
    ItemSelector, NameError, OperationOverlay, OverlayClass, Paginator, Scope, TokenPair,
};

type Entry = (&'static str, OperationOverlay);

pub(super) fn operations() -> Result<Vec<Entry>, NameError> {
    Ok(vec![
        secondary_network_acl_associations()?,
        secondary_network_acl_entries()?,
        secondary_network_acls()?,
        transit_gateway_network_function_attachments()?,
        virtual_edge_network_gateway_allowed_advertisements()?,
        virtual_edge_network_gateway_route_table_associations()?,
        virtual_edge_network_gateway_route_table_fib()?,
        virtual_edge_network_gateway_route_table_rib()?,
        virtual_edge_network_gateway_route_tables()?,
        virtual_edge_network_gateway_routes()?,
        virtual_edge_network_gateways()?,
        virtual_edge_network_route_server_peers()?,
    ])
}

fn secondary_network_acl_associations() -> Result<Entry, NameError> {
    Ok((
        "DescribeSecondaryNetworkAclAssociations",
        OperationOverlay {
            class: Some(OverlayClass::Enumerate),
            scope: Some(Scope::Region),
            items: Some(ItemSelector::parse("SecondaryNetworkAclAssociations")?),
            tags: Some(path("Tags")?),
            identity: Some(Identity::Arn(path("SecondaryNetworkAclAssociationArn")?)),
            paginator: Some(token_paginator()?),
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
            paginator: Some(token_paginator()?),
            ..empty()
        },
    ))
}

fn secondary_network_acls() -> Result<Entry, NameError> {
    Ok((
        "DescribeSecondaryNetworkAcls",
        OperationOverlay {
            class: Some(OverlayClass::Enumerate),
            scope: Some(Scope::Region),
            items: Some(ItemSelector::parse("SecondaryNetworkAcls")?),
            tags: Some(path("Tags")?),
            identity: Some(Identity::Arn(path("SecondaryNetworkAclArn")?)),
            paginator: Some(token_paginator()?),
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
            paginator: Some(token_paginator()?),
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
            paginator: Some(token_paginator()?),
            ..empty()
        },
    ))
}

fn virtual_edge_network_gateway_route_table_associations() -> Result<Entry, NameError> {
    Ok((
        "DescribeVirtualEdgeNetworkGatewayRouteTableAssociations",
        OperationOverlay {
            class: Some(OverlayClass::Enumerate),
            scope: Some(Scope::Region),
            items: Some(ItemSelector::parse(
                "VirtualEdgeNetworkGatewayRouteTableAssociations",
            )?),
            tags: Some(path("Tags")?),
            identity: Some(Identity::Arn(path(
                "VirtualEdgeNetworkGatewayRouteTableAssociationArn",
            )?)),
            paginator: Some(token_paginator()?),
            ..empty()
        },
    ))
}

fn virtual_edge_network_gateway_route_table_fib() -> Result<Entry, NameError> {
    Ok((
        "DescribeVirtualEdgeNetworkGatewayRouteTableFib",
        OperationOverlay {
            class: Some(OverlayClass::Expand),
            scope: Some(Scope::Region),
            items: Some(ItemSelector::parse("VirtualEdgeNetworkGatewayRoutes")?),
            identity: Some(destination_identity()?),
            paginator: Some(token_paginator()?),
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

fn virtual_edge_network_gateway_route_table_rib() -> Result<Entry, NameError> {
    Ok((
        "DescribeVirtualEdgeNetworkGatewayRouteTableRib",
        OperationOverlay {
            class: Some(OverlayClass::Expand),
            scope: Some(Scope::Region),
            items: Some(ItemSelector::parse("VirtualEdgeNetworkGatewayRoutes")?),
            identity: Some(destination_identity()?),
            paginator: Some(token_paginator()?),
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
            paginator: Some(token_paginator()?),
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
            paginator: Some(token_paginator()?),
            ..empty()
        },
    ))
}

fn virtual_edge_network_gateways() -> Result<Entry, NameError> {
    Ok((
        "DescribeVirtualEdgeNetworkGateways",
        OperationOverlay {
            class: Some(OverlayClass::Enumerate),
            scope: Some(Scope::Region),
            items: Some(ItemSelector::parse("VirtualEdgeNetworkGateways")?),
            tags: Some(path("Tags")?),
            identity: Some(Identity::Arn(path("VirtualEdgeNetworkGatewayArn")?)),
            paginator: Some(token_paginator()?),
            ..empty()
        },
    ))
}

fn virtual_edge_network_route_server_peers() -> Result<Entry, NameError> {
    Ok((
        "DescribeVirtualEdgeNetworkRouteServerPeers",
        OperationOverlay {
            class: Some(OverlayClass::Enumerate),
            scope: Some(Scope::Region),
            items: Some(ItemSelector::parse("VirtualEdgeNetworkRouteServerPeers")?),
            tags: Some(path("Tags")?),
            identity: Some(Identity::Arn(path("VirtualEdgeNetworkRouteServerPeerArn")?)),
            paginator: Some(token_paginator()?),
            ..empty()
        },
    ))
}

fn token_paginator() -> Result<Paginator, NameError> {
    Ok(Paginator::Token(TokenPair {
        input: path("NextToken")?,
        output: path("NextToken")?,
        optional: false,
    }))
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
            IdentityLeaf::Key(vec![path("Ipv4DestinationCidrBlock")?]),
        )?,
        IdentityBranch::new(
            IdentityPredicate::Present(path("Ipv6DestinationCidrBlock")?),
            IdentityLeaf::Key(vec![path("Ipv6DestinationCidrBlock")?]),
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
