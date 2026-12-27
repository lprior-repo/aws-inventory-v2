use super::super::name;
use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            AcceptAttachment,
            AssociateConnectPeer,
            AssociateCustomerGateway,
            AssociateLink,
            AssociateTransitGatewayConnectPeer,
            AssociateContextStore,
            CreateConnectAttachment,
            CreateConnectPeer,
            CreateConnection,
            CreateContextStore,
            CreateCoreNetwork,
            CreateCoreNetworkPrefixListAssociation,
            CreateDevice,
            CreateDirectConnectGatewayAttachment,
            CreateGlobalNetwork,
            CreateLink,
            CreateSite,
            CreateSiteToSiteVpnAttachment,
            CreateTransitGatewayPeering,
            CreateSseConnect,
            CreateSseConnectAttachment,
            CreateSseConnectTransitGatewayAttachment,
            CreateTransitGatewayRouteTableAttachment,
            CreateVpcAttachment,
            DeleteAttachment,
            DeleteConnectPeer,
            DeleteConnection,
            DeleteCoreNetwork,
            DeleteCoreNetworkPolicyVersion,
            DeleteCoreNetworkPrefixListAssociation,
            DeleteDevice,
            DeleteGlobalNetwork,
            DeleteLink,
            DeletePeering,
            DeleteResourcePolicy,
            DeleteContextStore,
            DeleteSseConnect,
            DeleteSseConnectTransitGatewayAttachment,
            DeleteSite,
            DeregisterTransitGateway,
            DisassociateConnectPeer,
            DisassociateCustomerGateway,
            DisassociateLink,
            DisassociateTransitGatewayConnectPeer,
            DisassociateContextStore,
            ExecuteCoreNetworkChangeSet,
            PutAttachmentRoutingPolicyLabel,
            PutCoreNetworkPolicy,
            PutResourcePolicy,
            RegisterTransitGateway,
            RejectAttachment,
            RemoveAttachmentRoutingPolicyLabel,
            RestoreCoreNetworkPolicyVersion,
            StartOrganizationServiceAccessUpdate,
            StartRouteAnalysis,
            TagResource,
            UntagResource,
            UpdateAttachmentNatConfiguration,
            UpdateConnection,
            UpdateCoreNetwork,
            UpdateDevice,
            UpdateDirectConnectGatewayAttachment,
            UpdateGlobalNetwork,
            UpdateLink,
            UpdateNetworkResourceMetadata,
            UpdateSite,
            UpdateVpcAttachment,
            UpdateContextStore,
            UpdateSseConnect
        ],
        DenyReason::Mutating,
    ),
    Group::context(
        ops![
            GetConnectAttachment,
            GetDirectConnectGatewayAttachment,
            GetSiteToSiteVpnAttachment,
            GetTransitGatewayRouteTableAttachment,
            GetVpcAttachment
        ],
        "AttachmentId",
    ),
    Group::context(ops![GetConnectPeer], "ConnectPeerId"),
    Group::context(
        ops![
            GetConnectPeerAssociations,
            GetCustomerGatewayAssociations,
            GetLinkAssociations,
            GetNetworkResourceCounts,
            GetNetworkResourceRelationships,
            GetNetworkResources,
            GetNetworkTelemetry,
            GetTransitGatewayConnectPeerAssociations,
            GetTransitGatewayRegistrations
        ],
        "GlobalNetworkId",
    ),
    Group::context(
        ops![
            GetCoreNetwork,
            GetCoreNetworkPolicy,
            ListAttachmentRoutingPolicyAssociations,
            ListCoreNetworkPolicyVersions,
            ListCoreNetworkPrefixListAssociations
        ],
        "CoreNetworkId",
    ),
    Group::context(
        ops![GetCoreNetworkChangeEvents, GetCoreNetworkChangeSet],
        "CoreNetworkId, PolicyVersionId",
    ),
    Group::context(
        ops![GetNetworkRoutes],
        "GlobalNetworkId, RouteTableIdentifier",
    ),
    Group::context(ops![GetResourcePolicy, ListTagsForResource], "ResourceArn"),
    Group::context(ops![GetRouteAnalysis], "GlobalNetworkId, RouteAnalysisId"),
    Group::context(ops![GetTransitGatewayPeering], "PeeringId"),
    Group::summary(ops![
        ListAttachmentNatConfigurations,
        ListOrganizationServiceAccessStatus
    ]),
    Group::context(
        ops![ListCoreNetworkRoutingInformation],
        "CoreNetworkId, SegmentName, EdgeLocation",
    ),
    Group::defer(
        ops![ListCoreNetworks],
        "The modeled collection includes owned and shared core networks without an account-owner request filter; no owned-only selector is available.",
    ),
    Group::defer(
        ops![
            GetContextStore,
            GetContextStoreAssociation,
            GetContextVersion,
            GetSseConnect,
            GetSseConnectAttachment,
            GetSseConnectRoutes,
            GetSseConnectTransitGatewayAttachment,
            ListContextChanges,
            ListContextStoreAssociations,
            ListContexts,
            ListSSERegions
        ],
        "Requires a modeled context-store or SSE-connect identifier not produced by a reviewed inventory root.",
    ),
];

const GLOBAL_NETWORK_BINDING: &[(&str, &str, &str)] = &[(
    "GlobalNetworkId",
    "DescribeGlobalNetworks",
    "GlobalNetworkId",
)];

const RESOURCES: &[Resource] = &[
    Resource::account_inventory(
        "DescribeGlobalNetworks",
        "GlobalNetworks",
        Id::Arn("GlobalNetworkArn"),
        Some(("NextToken", "NextToken")),
        &["GlobalNetworkArn", "GlobalNetworkId", "State"],
        Some("Tags"),
    ),
    Resource::account_inventory(
        "ListAttachments",
        "Attachments",
        Id::Key(&["AttachmentId"]),
        Some(("NextToken", "NextToken")),
        &[
            "AttachmentId",
            "CoreNetworkId",
            "CoreNetworkArn",
            "OwnerAccountId",
            "AttachmentType",
            "State",
            "ResourceArn",
            "SegmentName",
            "NetworkFunctionGroupName",
        ],
        Some("Tags"),
    ),
    Resource::account_inventory(
        "ListConnectPeers",
        "ConnectPeers",
        Id::Key(&["ConnectPeerId"]),
        Some(("NextToken", "NextToken")),
        &[
            "ConnectPeerId",
            "CoreNetworkId",
            "ConnectAttachmentId",
            "ConnectPeerState",
            "SubnetArn",
        ],
        Some("Tags"),
    ),
    Resource::account_inventory(
        "ListPeerings",
        "Peerings",
        Id::Key(&["PeeringId"]),
        Some(("NextToken", "NextToken")),
        &[
            "PeeringId",
            "CoreNetworkId",
            "CoreNetworkArn",
            "OwnerAccountId",
            "PeeringType",
            "State",
            "ResourceArn",
        ],
        Some("Tags"),
    ),
    Resource {
        bindings: GLOBAL_NETWORK_BINDING,
        ..Resource::account_inventory(
            "GetSites",
            "Sites",
            Id::Arn("SiteArn"),
            Some(("NextToken", "NextToken")),
            &["SiteArn", "SiteId", "GlobalNetworkId", "State"],
            Some("Tags"),
        )
    },
    Resource {
        bindings: GLOBAL_NETWORK_BINDING,
        ..Resource::account_inventory(
            "GetDevices",
            "Devices",
            Id::Arn("DeviceArn"),
            Some(("NextToken", "NextToken")),
            &[
                "DeviceArn",
                "DeviceId",
                "GlobalNetworkId",
                "Type",
                "SiteId",
                "State",
            ],
            Some("Tags"),
        )
    },
    Resource {
        bindings: GLOBAL_NETWORK_BINDING,
        ..Resource::account_inventory(
            "GetLinks",
            "Links",
            Id::Arn("LinkArn"),
            Some(("NextToken", "NextToken")),
            &[
                "LinkArn",
                "LinkId",
                "GlobalNetworkId",
                "SiteId",
                "Type",
                "State",
            ],
            Some("Tags"),
        )
    },
    Resource {
        bindings: GLOBAL_NETWORK_BINDING,
        ..Resource::account_inventory(
            "GetConnections",
            "Connections",
            Id::Arn("ConnectionArn"),
            Some(("NextToken", "NextToken")),
            &[
                "ConnectionArn",
                "ConnectionId",
                "GlobalNetworkId",
                "DeviceId",
                "ConnectedDeviceId",
                "LinkId",
                "ConnectedLinkId",
                "State",
            ],
            Some("Tags"),
        )
    },
    Resource::account_inventory(
        "ListContextStores",
        "ContextStores",
        Id::Arn("ContextStoreArn"),
        Some(("NextToken", "NextToken")),
        &["ContextStoreArn", "ContextStoreId", "GlobalNetworkId"],
        None,
    ),
    Resource::account_inventory(
        "ListSseConnectTransitGatewayAttachments",
        "SseConnectTransitGatewayAttachments",
        Id::Arn("SseConnectTransitGatewayAttachmentArn"),
        Some(("NextToken", "NextToken")),
        &[
            "SseConnectTransitGatewayAttachmentArn",
            "SseConnectTransitGatewayAttachmentId",
            "SseConnectId",
            "State",
        ],
        None,
    ),
    Resource::account_inventory(
        "ListSseConnects",
        "SseConnects",
        Id::Arn("SseConnectArn"),
        Some(("NextToken", "NextToken")),
        &["SseConnectArn", "SseConnectId", "Description", "State"],
        None,
    ),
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
