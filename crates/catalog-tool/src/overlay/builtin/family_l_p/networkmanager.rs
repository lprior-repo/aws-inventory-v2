use super::super::name;
use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        AcceptAttachment, AssociateConnectPeer, AssociateCustomerGateway, AssociateLink,
        AssociateTransitGatewayConnectPeer, AssociateContextStore, CreateConnectAttachment,
        CreateConnectPeer, CreateConnection, CreateContextStore, CreateCoreNetwork,
        CreateCoreNetworkPrefixListAssociation, CreateDevice, CreateDirectConnectGatewayAttachment,
        CreateGlobalNetwork, CreateLink, CreateSite, CreateSiteToSiteVpnAttachment,
        CreateTransitGatewayPeering, CreateSseConnect, CreateSseConnectAttachment,
        CreateSseConnectTransitGatewayAttachment, CreateTransitGatewayRouteTableAttachment,
        CreateVpcAttachment, DeleteAttachment, DeleteConnectPeer, DeleteConnection,
        DeleteCoreNetwork, DeleteCoreNetworkPolicyVersion, DeleteCoreNetworkPrefixListAssociation,
        DeleteDevice, DeleteGlobalNetwork, DeleteLink, DeletePeering, DeleteResourcePolicy,
        DeleteContextStore, DeleteSseConnect, DeleteSseConnectTransitGatewayAttachment, DeleteSite,
        DeregisterTransitGateway, DisassociateConnectPeer, DisassociateCustomerGateway,
        DisassociateLink, DisassociateTransitGatewayConnectPeer, DisassociateContextStore,
        ExecuteCoreNetworkChangeSet, PutAttachmentRoutingPolicyLabel, PutCoreNetworkPolicy,
        PutResourcePolicy, RegisterTransitGateway, RejectAttachment,
        RemoveAttachmentRoutingPolicyLabel, RestoreCoreNetworkPolicyVersion,
        StartOrganizationServiceAccessUpdate, StartRouteAnalysis, TagResource, UntagResource,
        UpdateAttachmentNatConfiguration, UpdateConnection, UpdateCoreNetwork, UpdateDevice,
        UpdateDirectConnectGatewayAttachment, UpdateGlobalNetwork, UpdateLink,
        UpdateNetworkResourceMetadata, UpdateSite, UpdateVpcAttachment, UpdateContextStore,
        UpdateSseConnect,
    ],
    context("AttachmentId") => [
        GetConnectAttachment, GetDirectConnectGatewayAttachment, GetSiteToSiteVpnAttachment,
        GetTransitGatewayRouteTableAttachment, GetVpcAttachment,
    ],
    context("ConnectPeerId") => [GetConnectPeer],
    context("GlobalNetworkId") => [
        GetConnectPeerAssociations, GetCustomerGatewayAssociations, GetLinkAssociations,
        GetNetworkResourceCounts, GetNetworkResourceRelationships, GetNetworkResources,
        GetNetworkTelemetry, GetTransitGatewayConnectPeerAssociations,
        GetTransitGatewayRegistrations,
    ],
    context("CoreNetworkId") => [
        GetCoreNetwork, GetCoreNetworkPolicy, ListAttachmentRoutingPolicyAssociations,
        ListCoreNetworkPolicyVersions, ListCoreNetworkPrefixListAssociations,
    ],
    context("CoreNetworkId, PolicyVersionId") => [GetCoreNetworkChangeEvents, GetCoreNetworkChangeSet],
    context("GlobalNetworkId, RouteTableIdentifier") => [GetNetworkRoutes],
    context("ResourceArn") => [GetResourcePolicy, ListTagsForResource],
    context("GlobalNetworkId, RouteAnalysisId") => [GetRouteAnalysis],
    context("PeeringId") => [GetTransitGatewayPeering],
    summary => [ListAttachmentNatConfigurations, ListOrganizationServiceAccessStatus],
    context("CoreNetworkId, SegmentName, EdgeLocation") => [ListCoreNetworkRoutingInformation],
    defer("The modeled collection includes owned and shared core networks without an account-owner request filter; no owned-only selector is available.") => [
        ListCoreNetworks,
    ],
    defer("Requires a modeled context-store or SSE-connect identifier not produced by a reviewed inventory root.") => [
        GetContextStore, GetContextStoreAssociation, GetContextVersion, GetSseConnect,
        GetSseConnectAttachment, GetSseConnectRoutes, GetSseConnectTransitGatewayAttachment,
        ListContextChanges, ListContextStoreAssociations, ListContexts, ListSSERegions,
    ],
};

const GLOBAL_NETWORK_BINDING: &[(&str, &str, &str)] = &[(
    "GlobalNetworkId",
    "DescribeGlobalNetworks",
    "GlobalNetworkId",
)];

const RESOURCES: &[Resource] = &[
    inventory!(Account "DescribeGlobalNetworks", "GlobalNetworks", Id::Arn("GlobalNetworkArn"), Next,
        &["GlobalNetworkArn", "GlobalNetworkId", "State"], tags: "Tags"),
    inventory!(Account "ListAttachments", "Attachments", Id::Key(&["AttachmentId"]), Next,
        &[
            "AttachmentId", "CoreNetworkId", "CoreNetworkArn", "OwnerAccountId", "AttachmentType",
            "State", "ResourceArn", "SegmentName", "NetworkFunctionGroupName",
        ], tags: "Tags"),
    inventory!(Account "ListConnectPeers", "ConnectPeers", Id::Key(&["ConnectPeerId"]), Next,
        &["ConnectPeerId", "CoreNetworkId", "ConnectAttachmentId", "ConnectPeerState", "SubnetArn"], tags: "Tags"),
    inventory!(Account "ListPeerings", "Peerings", Id::Key(&["PeeringId"]), Next,
        &[
            "PeeringId", "CoreNetworkId", "CoreNetworkArn", "OwnerAccountId", "PeeringType",
            "State", "ResourceArn",
        ], tags: "Tags"),
    Resource {
        bindings: GLOBAL_NETWORK_BINDING,
        ..inventory!(Account "GetSites", "Sites", Id::Arn("SiteArn"), Next,
            &["SiteArn", "SiteId", "GlobalNetworkId", "State"], tags: "Tags")
    },
    Resource {
        bindings: GLOBAL_NETWORK_BINDING,
        ..inventory!(Account "GetDevices", "Devices", Id::Arn("DeviceArn"), Next,
            &["DeviceArn", "DeviceId", "GlobalNetworkId", "Type", "SiteId", "State"], tags: "Tags")
    },
    Resource {
        bindings: GLOBAL_NETWORK_BINDING,
        ..inventory!(Account "GetLinks", "Links", Id::Arn("LinkArn"), Next,
            &["LinkArn", "LinkId", "GlobalNetworkId", "SiteId", "Type", "State"], tags: "Tags")
    },
    Resource {
        bindings: GLOBAL_NETWORK_BINDING,
        ..inventory!(Account "GetConnections", "Connections", Id::Arn("ConnectionArn"), Next,
            &[
                "ConnectionArn", "ConnectionId", "GlobalNetworkId", "DeviceId", "ConnectedDeviceId",
                "LinkId", "ConnectedLinkId", "State",
            ], tags: "Tags")
    },
    inventory!(Account "ListContextStores", "ContextStores", Id::Arn("ContextStoreArn"), Next,
        &["ContextStoreArn", "ContextStoreId", "GlobalNetworkId"]),
    inventory!(Account "ListSseConnectTransitGatewayAttachments", "SseConnectTransitGatewayAttachments", Id::Arn("SseConnectTransitGatewayAttachmentArn"), Next,
    &[
        "SseConnectTransitGatewayAttachmentArn", "SseConnectTransitGatewayAttachmentId",
        "SseConnectId", "State",
    ]),
    inventory!(Account "ListSseConnects", "SseConnects", Id::Arn("SseConnectArn"), Next,
        &["SseConnectArn", "SseConnectId", "Description", "State"]),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let mut overlay = compile("networkmanager", GROUPS, RESOURCES)?;
    let plan = overlay
        .operations
        .get_mut(&name("ListSseConnects")?)
        .ok_or_else(|| NameError {
            value: "ListSseConnects".to_owned(),
        })?;
    plan.page_size = Some(100);
    Ok(overlay)
}
