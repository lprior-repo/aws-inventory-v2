use super::super::lowering::{cursor, keys, operations, plan};
use super::super::path;
use crate::overlay::{
    Binding, BindingTransform, NameError, OperationName, OperationOverlay, Paginator,
};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "DescribeNetworkingFlexCostAllocationPolicyAssociations" => super::regional_list("FcaPolicyAssociations", "FcaPolicyAssociationId")?,
        "DescribeOutpostLags" => super::tagged_list("OutpostLags", "OutpostLagId")?,
        "DescribePlacementGroups" => plan!(
            Enumerate Region "PlacementGroups", keys(&["GroupId"])?, Paginator::None, tags: Some(path("Tags")?)),
        "DescribePrincipalIdFormat" => super::regional_list("Principals", "Arn")?,
        "DescribePublicIpv4Pools" => super::tagged_list("PublicIpv4Pools", "PoolId")?,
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
        "DescribeReservedInstancesModifications" => super::regional_list("ReservedInstancesModifications", "ReservedInstancesModificationId")?,
        "DescribeRouteServerEndpoints" => super::tagged_list("RouteServerEndpoints", "RouteServerEndpointId")?,
        "DescribeRouteServerPeers" => super::tagged_list("RouteServerPeers", "RouteServerPeerId")?,
        "DescribeRouteServers" => super::tagged_list("RouteServers", "RouteServerId")?,
        "DescribeScheduledInstances" => super::regional_list("ScheduledInstanceSet", "ScheduledInstanceId")?,
        "DescribeSecondaryInterfaces" => super::tagged_list("SecondaryInterfaces", "SecondaryInterfaceId")?,
        "DescribeSecondaryNetworks" => super::tagged_list("SecondaryNetworks", "SecondaryNetworkId")?,
        "DescribeSecondarySubnets" => super::tagged_list("SecondarySubnets", "SecondarySubnetId")?,
    })
}
