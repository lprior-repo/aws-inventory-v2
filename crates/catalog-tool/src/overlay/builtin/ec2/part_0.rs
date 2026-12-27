use super::super::lowering::{cursor, keys, operations, plan};
use super::super::{empty, path};
use crate::overlay::{
    FixedValue, ItemSelector, NameError, NestedItems, OperationOverlay, OverlayClass, Paginator,
    Scope,
};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "DescribeVpcs" => plan!(
            Enumerate Region "Vpcs", keys(&["VpcId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeSubnets" => plan!(
            Enumerate Region "Subnets", keys(&["SubnetId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeRegions" => plan!(Enumerate Account "Regions", keys(&["RegionName"])?, Paginator::None,
            fixed: [(path("AllRegions")?, FixedValue::Boolean(false))].into_iter().collect()),
        "DescribeInstances" => OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::Nested(NestedItems {
            parents: path("Reservations")?,
            items: path("Instances")?,
            owner: path("OwnerId")?,
        })),
        page_size: Some(1000),
        tags: Some(path("Tags")?),
        identity: Some(keys(&["InstanceId"])?),
        paginator: Some(cursor("NextToken", "NextToken")?),
        ..empty()
    },
        "DescribeInternetGateways" => plan!(
            Enumerate Region "InternetGateways", keys(&["InternetGatewayId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeNatGateways" => plan!(
            Enumerate Region "NatGateways", keys(&["NatGatewayId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeNetworkAcls" => plan!(
            Enumerate Region "NetworkAcls", keys(&["NetworkAclId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeNetworkInterfaces" => plan!(
            Enumerate Region "NetworkInterfaces", keys(&["NetworkInterfaceId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("TagSet")?),
            fixed: [(path("IncludeManagedResources")?, FixedValue::Boolean(true))].into_iter().collect()),
        "DescribeRouteTables" => plan!(
            Enumerate Region "RouteTables", keys(&["RouteTableId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeSecurityGroups" => plan!(
            Enumerate Region "SecurityGroups", keys(&["GroupId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeVolumes" => plan!(
            Enumerate Region "Volumes", keys(&["VolumeId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            fixed: [(path("IncludeManagedResources")?, FixedValue::Boolean(true))].into_iter().collect()),
        "DescribeVpcEndpoints" => plan!(
            Enumerate Region "VpcEndpoints", keys(&["VpcEndpointId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeVpcPeeringConnections" => plan!(
            Enumerate Region "VpcPeeringConnections", keys(&["VpcPeeringConnectionId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeAccountAttributes" => plan!(
            Enumerate Region "AccountAttributes", keys(&["AttributeName"])?, Paginator::None),
        "DescribeAddressTransfers" => plan!(
            Enumerate Region "AddressTransfers", keys(&["AllocationId"])?, cursor("NextToken", "NextToken")?,
            page_size: Some(10)),
        "DescribeAddresses" => plan!(
            Enumerate Region "Addresses", keys(&["PublicIp"])?, Paginator::None, tags: Some(path("Tags")?)),
        "DescribeAddressesAttribute" => plan!(
            Enumerate Region "Addresses", keys(&["AllocationId"])?, cursor("NextToken", "NextToken")?),
    })
}
