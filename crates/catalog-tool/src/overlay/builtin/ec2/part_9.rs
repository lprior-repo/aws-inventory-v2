use super::super::{empty, name, path};
use crate::classes::DenyReason;
use crate::overlay::{
    Binding, Identity, IdentityField, ItemSelector, NameError, OperationOverlay, OverlayClass,
    Paginator, Scope, TokenPair,
};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
("DescribeVpcBlockPublicAccessOptions", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("$")?),
        identity: Some(Identity::Key(vec![path("VpcBlockPublicAccessOptions.AwsAccountId")?, path("VpcBlockPublicAccessOptions.AwsRegion")?])),
        paginator: Some(Paginator::None),
        ..empty()
    }),
("DescribeVpcClassicLink", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("Vpcs")?),
        identity: Some(Identity::Key(vec![path("VpcId")?])),
        paginator: Some(Paginator::None),
        ..empty()
    }),
("DescribeVpcClassicLinkDnsSupport", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("Vpcs")?),
        identity: Some(Identity::Key(vec![path("VpcId")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("NextToken")?, output: path("NextToken")?, optional: false })),
        ..empty()
    }),
("DescribeVpcEncryptionControls", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("VpcEncryptionControls")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("VpcEncryptionControlId")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("NextToken")?, output: path("NextToken")?, optional: false })),
        ..empty()
    }),
("DescribeVpcEndpointAssociations", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("VpcEndpointAssociations")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("Id")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("NextToken")?, output: path("NextToken")?, optional: false })),
        ..empty()
    }),
("DescribeVpcEndpointConnectionNotifications", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("ConnectionNotificationSet")?),
        identity: Some(Identity::Key(vec![path("ConnectionNotificationId")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("NextToken")?, output: path("NextToken")?, optional: false })),
        ..empty()
    }),
("DescribeVpcEndpointConnections", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("VpcEndpointConnections")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("VpcEndpointConnectionId")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("NextToken")?, output: path("NextToken")?, optional: false })),
        ..empty()
    }),
("DescribeVpcEndpointServiceConfigurations", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("ServiceConfigurations")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("ServiceId")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("NextToken")?, output: path("NextToken")?, optional: false })),
        ..empty()
    }),
("DescribeVpcEndpointServicePermissions", OperationOverlay {
        class: Some(OverlayClass::Expand),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("AllowedPrincipals")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("ServiceId")?, path("ServicePermissionId")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("NextToken")?, output: path("NextToken")?, optional: false })),
        bind: [(path("ServiceId")?, Binding::From { operation: name("DescribeVpcEndpointServiceConfigurations")?, path: path("ServiceId")? })].into_iter().collect(),
        ..empty()
    }),
("DescribeVpcEndpointServices", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::ReferenceData)),
        ..empty()
    }),
("DescribeVpnConcentrators", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("VpnConcentrators")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("VpnConcentratorId")?])),
        paginator: Some(Paginator::Token(TokenPair { input: path("NextToken")?, output: path("NextToken")?, optional: false })),
        ..empty()
    }),
("DescribeVpnConnections", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("VpnConnections")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("VpnConnectionId")?])),
        exclude_response_members: vec![
            path("VpnConnections.CustomerGatewayConfiguration")?,
            path("VpnConnections.Options.TunnelOptions.PreSharedKey")?,
        ],
        paginator: Some(Paginator::None),
        ..empty()
    }),
("DescribeVpnGateways", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("VpnGateways")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("VpnGatewayId")?])),
        paginator: Some(Paginator::None),
        ..empty()
    }),
("GetActiveVpnTunnelStatus", OperationOverlay {
        class: Some(OverlayClass::Defer),
        defer_reason: Some("Requires VpnConnectionId and VpnTunnelOutsideIpAddress; DescribeVpnConnections can safely discover connection IDs, but TunnelOptions lacks stable tunnel outside-IP identity needed for correlated status lookup.".to_owned()),
        ..empty()
    }),
("GetAllowedImagesSettings", OperationOverlay {
        class: Some(OverlayClass::Defer),
        defer_reason: Some("State, ImageCriteria[] and ManagedBy describe an account/region singleton without an output resource identifier; requires context-derived identity.".to_owned()),
        ..empty()
    }),
("GetAssociatedEnclaveCertificateIamRoles", OperationOverlay {
        class: Some(OverlayClass::Defer),
        defer_reason: Some("Requires CertificateArn from ACM/IAM rather than an EC2 enumeration; AssociatedRoles[] also omits the certificate parent needed for association identity.".to_owned()),
        ..empty()
    }),
("GetAssociatedIpv6PoolCidrs", OperationOverlay {
        class: Some(OverlayClass::Expand),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("Ipv6CidrAssociations")?),
        identity: Some(Identity::CorrelatedKey(vec![IdentityField::Request(path("PoolId")?), IdentityField::Selected(path("Ipv6Cidr")?)])),
        paginator: Some(Paginator::Token(TokenPair { input: path("NextToken")?, output: path("NextToken")?, optional: false })),
        bind: [(path("PoolId")?, Binding::From { operation: name("DescribeIpv6Pools")?, path: path("PoolId")? })].into_iter().collect(),
        ..empty()
    }),
("GetAwsNetworkPerformanceData", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::Content)),
        ..empty()
    }),
("GetCapacityManagerAttributes", OperationOverlay {
        class: Some(OverlayClass::Defer),
        defer_reason: Some("CapacityManagerStatus, OrganizationsAccess and IngestionStatus are mutable account settings without an output identifier; requires contextual singleton identity and home-region handling.".to_owned()),
        ..empty()
    }),
("GetCapacityManagerMetricData", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::Content)),
        ..empty()
    })
    ])
}
