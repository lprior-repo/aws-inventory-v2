use super::super::lowering::{cursor, from_binding, keys, operations, plan};
use super::super::path;
use crate::overlay::{Identity, IdentityField, NameError, OperationOverlay, Paginator};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "DescribeVpcBlockPublicAccessOptions" => plan!(
            Enumerate Region "$", keys(&["VpcBlockPublicAccessOptions.AwsAccountId", "VpcBlockPublicAccessOptions.AwsRegion"])?, Paginator::None),
        "DescribeVpcClassicLink" => plan!(Enumerate Region "Vpcs", keys(&["VpcId"])?, Paginator::None),
        "DescribeVpcClassicLinkDnsSupport" => super::regional_list("Vpcs", "VpcId")?,
        "DescribeVpcEncryptionControls" => super::tagged_list("VpcEncryptionControls", "VpcEncryptionControlId")?,
        "DescribeVpcEndpointAssociations" => super::tagged_list("VpcEndpointAssociations", "Id")?,
        "DescribeVpcEndpointConnectionNotifications" => super::regional_list("ConnectionNotificationSet", "ConnectionNotificationId")?,
        "DescribeVpcEndpointConnections" => super::tagged_list("VpcEndpointConnections", "VpcEndpointConnectionId")?,
        "DescribeVpcEndpointServiceConfigurations" => super::tagged_list("ServiceConfigurations", "ServiceId")?,
        "DescribeVpcEndpointServicePermissions" => plan!(
            Expand Region "AllowedPrincipals", keys(&["ServiceId", "ServicePermissionId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            bind: from_binding("ServiceId", "DescribeVpcEndpointServiceConfigurations", "ServiceId")?),
        "DescribeVpnConcentrators" => super::tagged_list("VpnConcentrators", "VpnConcentratorId")?,
        "DescribeVpnConnections" => plan!(
            Enumerate Region "VpnConnections", keys(&["VpnConnectionId"])?, Paginator::None,
            tags: Some(path("Tags")?),
            exclude_response_members: vec![
                path("VpnConnections.CustomerGatewayConfiguration")?,
                path("VpnConnections.Options.TunnelOptions.PreSharedKey")?,
        ]),
        "DescribeVpnGateways" => plan!(
            Enumerate Region "VpnGateways", keys(&["VpnGatewayId"])?, Paginator::None, tags: Some(path("Tags")?)),
        "GetAssociatedIpv6PoolCidrs" => plan!(
            Expand Region "Ipv6CidrAssociations", Identity::CorrelatedKey(vec![IdentityField::Request(path("PoolId")?), IdentityField::Selected(path("Ipv6Cidr")?)]), cursor("NextToken", "NextToken")?,
            bind: from_binding("PoolId", "DescribeIpv6Pools", "PoolId")?),
    })
}
