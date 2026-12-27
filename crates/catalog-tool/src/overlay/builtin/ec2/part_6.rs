use super::super::lowering::{cursor, keys, operations, plan};
use super::super::path;
use crate::overlay::{
    Binding, BindingTransform, NameError, OperationName, OperationOverlay, Paginator,
};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "DescribeNetworkingFlexCostAllocationPolicyAssociations" => plan!(
            Enumerate Region "FcaPolicyAssociations", keys(&["FcaPolicyAssociationId"])?, cursor("NextToken", "NextToken")?),
        "DescribeOutpostLags" => plan!(
            Enumerate Region "OutpostLags", keys(&["OutpostLagId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribePlacementGroups" => plan!(
            Enumerate Region "PlacementGroups", keys(&["GroupId"])?, Paginator::None, tags: Some(path("Tags")?)),
        "DescribePrincipalIdFormat" => plan!(
            Enumerate Region "Principals", keys(&["Arn"])?, cursor("NextToken", "NextToken")?),
        "DescribePublicIpv4Pools" => plan!(
            Enumerate Region "PublicIpv4Pools", keys(&["PoolId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeReplaceRootVolumeTasks" => plan!(
            Enumerate Region "ReplaceRootVolumeTasks", keys(&["ReplaceRootVolumeTaskId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            bind: [(
            path("Filters")?,
            Binding::Transformed {
                binding: Box::new(Binding::From {
                    operation: OperationName::new("DescribeInstances")?,
                    path: path("InstanceId")?,
                }),
                transform: BindingTransform::FilterList("instance-id".to_owned()),
            },
        )]
        .into_iter()
        .collect()),
        "DescribeReservedInstances" => plan!(
            Enumerate Region "ReservedInstances", keys(&["ReservedInstancesId"])?, Paginator::None, tags: Some(path("Tags")?)),
        "DescribeReservedInstancesListings" => plan!(
            Enumerate Region "ReservedInstancesListings", keys(&["ReservedInstancesListingId"])?, Paginator::None, tags: Some(path("Tags")?)),
        "DescribeReservedInstancesModifications" => plan!(
            Enumerate Region "ReservedInstancesModifications", keys(&["ReservedInstancesModificationId"])?, cursor("NextToken", "NextToken")?),
        "DescribeRouteServerEndpoints" => plan!(
            Enumerate Region "RouteServerEndpoints", keys(&["RouteServerEndpointId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeRouteServerPeers" => plan!(
            Enumerate Region "RouteServerPeers", keys(&["RouteServerPeerId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeRouteServers" => plan!(
            Enumerate Region "RouteServers", keys(&["RouteServerId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeScheduledInstances" => plan!(
            Enumerate Region "ScheduledInstanceSet", keys(&["ScheduledInstanceId"])?, cursor("NextToken", "NextToken")?),
        "DescribeSecondaryInterfaces" => plan!(
            Enumerate Region "SecondaryInterfaces", keys(&["SecondaryInterfaceId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeSecondaryNetworks" => plan!(
            Enumerate Region "SecondaryNetworks", keys(&["SecondaryNetworkId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeSecondarySubnets" => plan!(
            Enumerate Region "SecondarySubnets", keys(&["SecondarySubnetId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
    })
}
