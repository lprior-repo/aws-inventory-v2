use super::super::lowering::{cursor, keys, operations, plan};
use super::super::{empty, path};
use crate::overlay::{
    FixedValue, ItemSelector, NameError, NestedItems, OperationOverlay, OverlayClass, Paginator,
    Scope,
};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "DescribeVpcs" => super::tagged_list("Vpcs", "VpcId")?,
        "DescribeSubnets" => super::tagged_list("Subnets", "SubnetId")?,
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
        "DescribeInternetGateways" => super::tagged_list("InternetGateways", "InternetGatewayId")?,
        "DescribeNatGateways" => super::tagged_list("NatGateways", "NatGatewayId")?,
        "DescribeNetworkAcls" => super::tagged_list("NetworkAcls", "NetworkAclId")?,
        "DescribeNetworkInterfaces" => plan!(
            Enumerate Region "NetworkInterfaces", keys(&["NetworkInterfaceId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("TagSet")?),
            fixed: [(path("IncludeManagedResources")?, FixedValue::Boolean(true))].into_iter().collect()),
        "DescribeRouteTables" => super::tagged_list("RouteTables", "RouteTableId")?,
        "DescribeSecurityGroups" => super::tagged_list("SecurityGroups", "GroupId")?,
        "DescribeVolumes" => plan!(
            Enumerate Region "Volumes", keys(&["VolumeId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            fixed: [(path("IncludeManagedResources")?, FixedValue::Boolean(true))].into_iter().collect()),
        "DescribeVpcEndpoints" => super::tagged_list("VpcEndpoints", "VpcEndpointId")?,
        "DescribeVpcPeeringConnections" => super::tagged_list("VpcPeeringConnections", "VpcPeeringConnectionId")?,
        "DescribeAccountAttributes" => plan!(
            Enumerate Region "AccountAttributes", keys(&["AttributeName"])?, Paginator::None),
        "DescribeAddressTransfers" => plan!(
            Enumerate Region "AddressTransfers", keys(&["AllocationId"])?, cursor("NextToken", "NextToken")?,
            page_size: Some(10)),
        "DescribeAddresses" => plan!(
            Enumerate Region "Addresses", keys(&["PublicIp"])?, Paginator::None, tags: Some(path("Tags")?)),
        "DescribeAddressesAttribute" => super::regional_list("Addresses", "AllocationId")?,
    })
}
