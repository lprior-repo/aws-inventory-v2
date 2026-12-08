use super::super::{empty, lowering::denied, name, path};
use crate::classes::DenyReason;
use crate::overlay::{
    Binding, FixedValue, Identity, ItemSelector, NameError, OperationOverlay, OverlayClass,
    Paginator, Scope,
};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
("DescribeSecurityGroupRules", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("SecurityGroupRules")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("SecurityGroupRuleId")?])),
        paginator: Some(super::required_next_token()?),
        ..empty()
    }),
("DescribeSecurityGroupVpcAssociations", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("SecurityGroupVpcAssociations")?),
        identity: Some(Identity::Key(vec![path("GroupId")?, path("VpcId")?])),
        paginator: Some(super::required_next_token()?),
        ..empty()
    }),
("DescribeServiceLinkVirtualInterfaces", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("ServiceLinkVirtualInterfaces")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("ServiceLinkVirtualInterfaceId")?])),
        paginator: Some(super::required_next_token()?),
        ..empty()
    }),
("DescribeSnapshotAttribute", OperationOverlay {
        class: Some(OverlayClass::Defer),
        defer_reason: Some("Requires SnapshotId and Attribute; createVolumePermission and productCodes require enum-input fanout and parent snapshot identity, not a single arbitrarily selected attribute.".to_owned()),
        ..empty()
    }),
("DescribeSnapshotTierStatus", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("SnapshotTierStatuses")?),
        identity: Some(Identity::Key(vec![path("SnapshotId")?])),
        paginator: Some(super::required_next_token()?),
        ..empty()
    }),
("DescribeSnapshots", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("Snapshots")?),
        tags: Some(path("Tags")?),
        fixed: [(path("OwnerIds")?, FixedValue::Strings(vec!["self".to_owned()]))].into_iter().collect(),
        identity: Some(Identity::Key(vec![path("SnapshotId")?])),
        paginator: Some(super::required_next_token()?),
        ..empty()
    }),
("DescribeSpotDatafeedSubscription", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("$")?),
        identity: Some(Identity::Key(vec![path("SpotDatafeedSubscription.OwnerId")?])),
        paginator: Some(Paginator::None),
        ..empty()
    }),
("DescribeSpotFleetInstances", OperationOverlay {
        class: Some(OverlayClass::Defer),
        defer_reason: Some("Required SpotFleetRequestId has only a content-bearing parent DescribeSpotFleetRequests, which remains denied because LaunchSpecifications[].UserData is returned; needs a safe parent-ID projection before expansion.".to_owned()),
        ..empty()
    }),
("DescribeSpotFleetRequestHistory", OperationOverlay {
        class: Some(OverlayClass::Defer),
        defer_reason: Some("Required SpotFleetRequestId has a denied content-bearing parent and StartTime requires an explicit history window; HistoryRecords[] also lacks a stable event ID.".to_owned()),
        ..empty()
    }),
("DescribeSpotFleetRequests", denied(DenyReason::Content)),
("DescribeSpotInstanceRequests", denied(DenyReason::Content)),
("DescribeSpotPriceHistory", denied(DenyReason::ReferenceData)),
("DescribeStaleSecurityGroups", OperationOverlay {
        class: Some(OverlayClass::Expand),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("StaleSecurityGroupSet")?),
        identity: Some(Identity::Key(vec![path("GroupId")?])),
        paginator: Some(super::required_next_token()?),
        bind: [(path("VpcId")?, Binding::From { operation: name("DescribeVpcs")?, path: path("VpcId")? })].into_iter().collect(),
        ..empty()
    }),
("DescribeStoreImageTasks", OperationOverlay {
        class: Some(OverlayClass::Defer),
        defer_reason: Some("StoreImageTaskResults[] can contain multiple tasks per AmiId with Bucket, TaskStartTime and S3ObjectKey; requires task-history identity instead of collapsing distinct tasks under the AMI ID.".to_owned()),
        ..empty()
    }),
("DescribeTags", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("Tags")?),
        identity: Some(Identity::Key(vec![path("ResourceId")?, path("Key")?])),
        paginator: Some(super::required_next_token()?),
        ..empty()
    }),
("DescribeTrafficMirrorFilterRules", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("TrafficMirrorFilterRules")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("TrafficMirrorFilterRuleId")?])),
        paginator: Some(super::required_next_token()?),
        ..empty()
    }),
("DescribeTrafficMirrorFilters", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("TrafficMirrorFilters")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("TrafficMirrorFilterId")?])),
        paginator: Some(super::required_next_token()?),
        ..empty()
    }),
("DescribeTrafficMirrorSessions", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("TrafficMirrorSessions")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("TrafficMirrorSessionId")?])),
        paginator: Some(super::required_next_token()?),
        ..empty()
    }),
("DescribeTrafficMirrorTargets", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("TrafficMirrorTargets")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("TrafficMirrorTargetId")?])),
        paginator: Some(super::required_next_token()?),
        ..empty()
    }),
("DescribeTransitGatewayAttachments", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("TransitGatewayAttachments")?),
        tags: Some(path("Tags")?),
        identity: Some(Identity::Key(vec![path("TransitGatewayAttachmentId")?])),
        paginator: Some(super::required_next_token()?),
        ..empty()
    })
    ])
}
