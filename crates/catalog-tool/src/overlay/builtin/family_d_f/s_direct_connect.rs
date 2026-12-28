use super::support::{Review, inventory_rows, karn, kkey, next};

service_policy! {
    "direct-connect", inventory_rows! {
        "DescribeConnections" => listed("connections", kkey(&["connectionId"]), next(),
            &["connectionId", "connectionName", "connectionState", "partnerName", "lagId", "awsLogicalDeviceId", "providerName", "portEncryptionStatus"])
            .tags("tags"),
        "DescribeDirectConnectGateways" => listed("directConnectGateways", kkey(&["directConnectGatewayId"]),
            next(),
            &["directConnectGatewayId", "directConnectGatewayName", "directConnectGatewayState", "stateChangeError"])
            .tags("tags").account(),
        "DescribeInterconnects" => listed("interconnects", kkey(&["interconnectId"]), next(),
            &["interconnectId", "interconnectName", "interconnectState", "lagId", "awsLogicalDeviceId", "providerName", "portEncryptionStatus"])
            .tags("tags"),
        "DescribeLags" => listed("lags", kkey(&["lagId"]), next(),
            &["lagId", "lagName", "lagState", "awsLogicalDeviceId", "providerName"]).tags("tags"),
        "ListResiliencyGroups" => listed("items", karn("resiliencyGroupArn"), next(),
            &["resiliencyGroupArn", "resiliencyGroupId", "resiliencyGroupName", "resiliencyGroupType", "state"]),
        "DescribeDirectConnectGatewayAssociationProposals" => bound(
            "directConnectGatewayAssociationProposals", kkey(&["directConnectGatewayId", "proposalId"]),
            next(),
            &[("directConnectGatewayId", "DescribeDirectConnectGateways", "directConnectGatewayId")],
            &["directConnectGatewayId", "proposalId"]).account(),
        "DescribeDirectConnectGatewayAssociations" => bound("directConnectGatewayAssociations",
            kkey(&["directConnectGatewayId", "associationId"]), next(),
            &[("directConnectGatewayId", "DescribeDirectConnectGateways", "directConnectGatewayId")],
            &["directConnectGatewayId", "associationId"]).account(),
        "DescribeDirectConnectGatewayAttachments" => bound("directConnectGatewayAttachments",
            kkey(&["directConnectGatewayId", "virtualInterfaceId"]), next(),
            &[("directConnectGatewayId", "DescribeDirectConnectGateways", "directConnectGatewayId")],
            &["directConnectGatewayId", "virtualInterfaceId"]).account(),
        "DescribeVirtualInterfaces" => listed("virtualInterfaces", kkey(&["virtualInterfaceId"]),
            next(),
            &["virtualInterfaceId", "connectionId", "virtualInterfaceName", "virtualInterfaceState", "virtualInterfaceType", "vlan", "location", "directConnectGatewayId"])
            .exclude(&["virtualInterfaces.authKey", "virtualInterfaces.bgpPeers.authKey", "virtualInterfaces.customerRouterConfig"]),
    }?;
    defer {
        ConfirmCustomerAgreement => Review::Summary("The confirmation of the terms of agreement when creating the connection/link aggregation group (LAG)."),
        CreateBGPPeer => Review::Summary("Creates a BGP peer on the specified virtual interface."),
        DeleteBGPPeer => Review::Summary("Deletes the specified BGP peer on the specified virtual interface with the specified customer address and ASN."),
        DeleteDirectConnectGatewayAssociation => Review::Summary("Deletes the association between the specified Direct Connect gateway and virtual private gateway."),
        DescribeCustomerMetadata => Review::Summary("Get and view a list of customer agreements, along with their signed status and whether the customer is an NNIPartner, NNIPartnerV2, or a nonPartner."),
        DescribeLocations => Review::Summary("Lists the Direct Connect locations in the current Amazon Web Services Region."),
        DescribeVirtualGateways => Review::Summary("Deprecated."),
        ListVirtualInterfaceRoutes => Review::Summary("Lists the routes for the specified virtual interface."),
        ListVirtualInterfaceTestHistory => Review::Summary("Lists the virtual interface failover test history."),
        UpdateDirectConnectGatewayAssociation => Review::Summary("Updates the specified attributes of the Direct Connect gateway association."),
    }
    model [
        AcceptDirectConnectGatewayAssociationProposal, AllocateConnectionOnInterconnect,
        AllocateHostedConnection, AllocatePrivateVirtualInterface, AllocatePublicVirtualInterface,
        AllocateTransitVirtualInterface, AssociateConnectionWithLag,
        AssociateConnectionsToResiliencyGroup, AssociateHostedConnection, AssociateMacSecKey,
        AssociateVirtualInterface, ConfirmConnection, ConfirmPrivateVirtualInterface,
        ConfirmPublicVirtualInterface, ConfirmTransitVirtualInterface, CreateConnection,
        CreateDirectConnectGateway, CreateDirectConnectGatewayAssociation,
        CreateDirectConnectGatewayAssociationProposal, CreateInterconnect, CreateLag,
        CreatePrivateVirtualInterface, CreatePublicVirtualInterface, CreateResiliencyGroup,
        CreateTransitVirtualInterface, DeleteConnection, DeleteDirectConnectGateway,
        DeleteDirectConnectGatewayAssociationProposal, DeleteInterconnect, DeleteLag,
        DeleteResiliencyGroup, DeleteVirtualInterface, DescribeConnectionLoa,
        DescribeConnectionsOnInterconnect, DescribeHostedConnections, DescribeInterconnectLoa,
        DescribeLoa, DescribeRouterConfiguration, DescribeTags, DisassociateConnectionFromLag,
        DisassociateConnectionsFromResiliencyGroup, DisassociateMacSecKey, GetResiliencyGroup,
        ListResiliencyGroupAssociations, StartBgpFailoverTest, StopBgpFailoverTest, TagResource,
        UntagResource, UpdateConnection, UpdateConnectionsBillingMode, UpdateDirectConnectGateway,
        UpdateLag, UpdateResiliencyGroup, UpdateVirtualInterfaceAttributes,
    ]
}
