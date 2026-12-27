use super::support::{inventory_rows, karn, kkey, next, reviewed_with_model_deferrals};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "direct-connect",
        inventory_rows! {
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
        }?,
        &[
            super::s_direct_connect_decisions_0::ENTRIES,
            super::s_direct_connect_decisions_1::ENTRIES,
        ],
        &[],
        MODEL_DEFERRALS,
    )
}

super::super::lowering::model_deferrals! { pub(super),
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
}
