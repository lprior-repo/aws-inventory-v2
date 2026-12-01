use super::super::{empty, path};
use crate::overlay::{
    FixedValue, Identity, ItemSelector, NameError, OperationOverlay, OverlayClass, Paginator,
    Scope, TokenPair,
};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
("DescribeTransitGatewayConnectPeers", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("TransitGatewayConnectPeers")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("TransitGatewayConnectPeerId")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("NextToken")?, output: path("NextToken")?, optional: false })),
        ..empty()
    }),
("DescribeTransitGatewayConnects", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("TransitGatewayConnects")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("TransitGatewayAttachmentId")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("NextToken")?, output: path("NextToken")?, optional: false })),
        ..empty()
    }),
("DescribeTransitGatewayMeteringPolicies", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("TransitGatewayMeteringPolicies")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("TransitGatewayMeteringPolicyId")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("NextToken")?, output: path("NextToken")?, optional: false })),
        ..empty()
    }),
("DescribeTransitGatewayMulticastDomains", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("TransitGatewayMulticastDomains")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("TransitGatewayMulticastDomainId")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("NextToken")?, output: path("NextToken")?, optional: false })),
        ..empty()
    }),
("DescribeTransitGatewayPeeringAttachments", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("TransitGatewayPeeringAttachments")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("TransitGatewayAttachmentId")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("NextToken")?, output: path("NextToken")?, optional: false })),
        ..empty()
    }),
("DescribeTransitGatewayPolicyTables", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("TransitGatewayPolicyTables")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("TransitGatewayPolicyTableId")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("NextToken")?, output: path("NextToken")?, optional: false })),
        ..empty()
    }),
("DescribeTransitGatewayRouteTableAnnouncements", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("TransitGatewayRouteTableAnnouncements")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("TransitGatewayRouteTableAnnouncementId")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("NextToken")?, output: path("NextToken")?, optional: false })),
        ..empty()
    }),
("DescribeTransitGatewayRouteTables", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("TransitGatewayRouteTables")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("TransitGatewayRouteTableId")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("NextToken")?, output: path("NextToken")?, optional: false })),
        ..empty()
    }),
("DescribeTransitGatewayVpcAttachments", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("TransitGatewayVpcAttachments")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("TransitGatewayAttachmentId")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("NextToken")?, output: path("NextToken")?, optional: false })),
        ..empty()
    }),
("DescribeTransitGateways", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("TransitGateways")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("TransitGatewayId")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("NextToken")?, output: path("NextToken")?, optional: false })),
        ..empty()
    }),
("DescribeTrunkInterfaceAssociations", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("InterfaceAssociations")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("AssociationId")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("NextToken")?, output: path("NextToken")?, optional: false })),
        ..empty()
    }),
("DescribeVerifiedAccessEndpoints", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("VerifiedAccessEndpoints")?),
        tags: Some(path("Tags")?),
        page_size: Some(200),
        identity: Some(Identity::Key(vec![path("VerifiedAccessEndpointId")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("NextToken")?, output: path("NextToken")?, optional: false })),
        ..empty()
    }),
("DescribeVerifiedAccessGroups", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("VerifiedAccessGroups")?),
        tags: Some(path("Tags")?),
        page_size: Some(200),
        identity: Some(Identity::Key(vec![path("VerifiedAccessGroupId")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("NextToken")?, output: path("NextToken")?, optional: false })),
        ..empty()
    }),
("DescribeVerifiedAccessInstanceLoggingConfigurations", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("LoggingConfigurations")?),
        identity: Some(Identity::Key(vec![path("VerifiedAccessInstanceId")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("NextToken")?, output: path("NextToken")?, optional: false })),
        ..empty()
    }),
("DescribeVerifiedAccessInstances", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("VerifiedAccessInstances")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("VerifiedAccessInstanceId")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("NextToken")?, output: path("NextToken")?, optional: false })),
        ..empty()
    }),
("DescribeVolumeAttribute", OperationOverlay {
        class: Some(OverlayClass::Defer),
        defer_reason: Some("Requires VolumeId and Attribute; autoEnableIO and productCodes require bounded attribute-input fanout and per-attribute identity to avoid dropping one result.".to_owned()),
        ..empty()
    }),
("DescribeVolumeStatus", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("VolumeStatuses")?),
        fixed: [(path("IncludeManagedResources")?, FixedValue::Boolean(true))].into_iter().collect(),
        identity: Some(Identity::Key(vec![path("VolumeId")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("NextToken")?, output: path("NextToken")?, optional: false })),
        ..empty()
    }),
("DescribeVolumesModifications", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("VolumesModifications")?),
        fixed: [(path("IncludeManagedResources")?, FixedValue::Boolean(true))].into_iter().collect(),
        identity: Some(Identity::Key(vec![path("VolumeId")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("NextToken")?, output: path("NextToken")?, optional: false })),
        ..empty()
    }),
("DescribeVpcAttribute", OperationOverlay {
        class: Some(OverlayClass::Defer),
        defer_reason: Some("Requires VpcId and Attribute; enableDnsSupport, enableDnsHostnames and enableNetworkAddressUsageMetrics require bounded enum-input fanout and contextual attribute identity.".to_owned()),
        ..empty()
    }),
("DescribeVpcBlockPublicAccessExclusions", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("VpcBlockPublicAccessExclusions")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("ExclusionId")?])),
        fixed: [(path("MaxResults")?, FixedValue::Integer(100))].into_iter().collect(),
        paginator: Some(Paginator::Token(TokenPair { input: path("NextToken")?, output: path("NextToken")?, optional: false })),
        ..empty()
    })
    ])
}
