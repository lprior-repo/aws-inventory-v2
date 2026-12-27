use super::super::lowering::{cursor, from_binding, keys, operations, plan};
use super::super::path;
use crate::overlay::{Identity, IdentityField, NameError, OperationOverlay, Paginator};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "DescribeVpcBlockPublicAccessOptions" => plan!(
            Enumerate Region "$", keys(&["VpcBlockPublicAccessOptions.AwsAccountId", "VpcBlockPublicAccessOptions.AwsRegion"])?, Paginator::None),
        "DescribeVpcClassicLink" => plan!(Enumerate Region "Vpcs", keys(&["VpcId"])?, Paginator::None),
        "DescribeVpcClassicLinkDnsSupport" => plan!(
            Enumerate Region "Vpcs", keys(&["VpcId"])?, cursor("NextToken", "NextToken")?),
        "DescribeVpcEncryptionControls" => plan!(
            Enumerate Region "VpcEncryptionControls", keys(&["VpcEncryptionControlId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeVpcEndpointAssociations" => plan!(
            Enumerate Region "VpcEndpointAssociations", keys(&["Id"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeVpcEndpointConnectionNotifications" => plan!(
            Enumerate Region "ConnectionNotificationSet", keys(&["ConnectionNotificationId"])?, cursor("NextToken", "NextToken")?),
        "DescribeVpcEndpointConnections" => plan!(
            Enumerate Region "VpcEndpointConnections", keys(&["VpcEndpointConnectionId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeVpcEndpointServiceConfigurations" => plan!(
            Enumerate Region "ServiceConfigurations", keys(&["ServiceId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeVpcEndpointServicePermissions" => plan!(
            Expand Region "AllowedPrincipals", keys(&["ServiceId", "ServicePermissionId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            bind: from_binding("ServiceId", "DescribeVpcEndpointServiceConfigurations", "ServiceId")?),
        "DescribeVpnConcentrators" => plan!(
            Enumerate Region "VpnConcentrators", keys(&["VpnConcentratorId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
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
