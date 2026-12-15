use super::super::{empty, lowering::denied, path};
use crate::classes::DenyReason;
use crate::overlay::{
    Binding, BindingTransform, Identity, ItemSelector, NameError, OperationName, OperationOverlay,
    OverlayClass, Paginator, Scope,
};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
("DescribeNetworkingFlexCostAllocationPolicyAssociations", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("FcaPolicyAssociations")?),
        identity: Some(Identity::Key(vec![path("FcaPolicyAssociationId")?])),
        paginator: Some(super::required_next_token()?),
        ..empty()
    }),
("DescribeOutpostLags", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("OutpostLags")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("OutpostLagId")?])),
        paginator: Some(super::required_next_token()?),
        ..empty()
    }),
("DescribePlacementGroups", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("PlacementGroups")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("GroupId")?])),
        paginator: Some(Paginator::None),
        ..empty()
    }),
("DescribePrefixLists", denied(DenyReason::ReferenceData)),
("DescribePrincipalIdFormat", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("Principals")?),
        identity: Some(Identity::Key(vec![path("Arn")?])),
        paginator: Some(super::required_next_token()?),
        ..empty()
    }),
("DescribePublicIpv4Pools", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("PublicIpv4Pools")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("PoolId")?])),
        paginator: Some(super::required_next_token()?),
        ..empty()
    }),
("DescribeReplaceRootVolumeTasks", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("ReplaceRootVolumeTasks")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("ReplaceRootVolumeTaskId")?])),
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
        .collect(),
        paginator: Some(super::required_next_token()?),
        ..empty()
    }),
("DescribeReservedInstances", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("ReservedInstances")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("ReservedInstancesId")?])),
        paginator: Some(Paginator::None),
        ..empty()
    }),
("DescribeReservedInstancesListings", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("ReservedInstancesListings")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("ReservedInstancesListingId")?])),
        paginator: Some(Paginator::None),
        ..empty()
    }),
("DescribeReservedInstancesModifications", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("ReservedInstancesModifications")?),
        identity: Some(Identity::Key(vec![path("ReservedInstancesModificationId")?])),
        paginator: Some(super::required_next_token()?),
        ..empty()
    }),
("DescribeReservedInstancesOfferings", denied(DenyReason::ReferenceData)),
("DescribeRouteServerEndpoints", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("RouteServerEndpoints")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("RouteServerEndpointId")?])),
        paginator: Some(super::required_next_token()?),
        ..empty()
    }),
("DescribeRouteServerPeers", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("RouteServerPeers")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("RouteServerPeerId")?])),
        paginator: Some(super::required_next_token()?),
        ..empty()
    }),
("DescribeRouteServers", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("RouteServers")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("RouteServerId")?])),
        paginator: Some(super::required_next_token()?),
        ..empty()
    }),
("DescribeScheduledInstanceAvailability", denied(DenyReason::ReferenceData)),
("DescribeScheduledInstances", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("ScheduledInstanceSet")?),
        identity: Some(Identity::Key(vec![path("ScheduledInstanceId")?])),
        paginator: Some(super::required_next_token()?),
        ..empty()
    }),
("DescribeSecondaryInterfaces", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("SecondaryInterfaces")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("SecondaryInterfaceId")?])),
        paginator: Some(super::required_next_token()?),
        ..empty()
    }),
("DescribeSecondaryNetworks", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("SecondaryNetworks")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("SecondaryNetworkId")?])),
        paginator: Some(super::required_next_token()?),
        ..empty()
    }),
("DescribeSecondarySubnets", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("SecondarySubnets")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("SecondarySubnetId")?])),
        paginator: Some(super::required_next_token()?),
        ..empty()
    }),
("DescribeSecurityGroupReferences", OperationOverlay {
        class: Some(OverlayClass::Defer),
        defer_reason: Some("Required GroupId is a list of group IDs; SecurityGroupReferenceSet[] also needs referencing VPC/peering/transit gateway conditional identity and source-to-list batching.".to_owned()),
        ..empty()
    })
    ])
}
