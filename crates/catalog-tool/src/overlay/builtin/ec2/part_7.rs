use super::super::lowering::{cursor, from_binding, keys, operations, plan};
use super::super::path;
use crate::overlay::{FixedValue, NameError, OperationOverlay, Paginator};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "DescribeSecurityGroupRules" => super::tagged_list("SecurityGroupRules", "SecurityGroupRuleId")?,
        "DescribeSecurityGroupVpcAssociations" => plan!(
            Enumerate Region "SecurityGroupVpcAssociations", keys(&["GroupId", "VpcId"])?, cursor("NextToken", "NextToken")?),
        "DescribeServiceLinkVirtualInterfaces" => super::tagged_list("ServiceLinkVirtualInterfaces", "ServiceLinkVirtualInterfaceId")?,
        "DescribeSnapshotTierStatus" => super::regional_list("SnapshotTierStatuses", "SnapshotId")?,
        "DescribeSnapshots" => plan!(
            Enumerate Region "Snapshots", keys(&["SnapshotId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            fixed: [(path("OwnerIds")?, FixedValue::Strings(vec!["self".to_owned()]))].into_iter().collect()),
        "DescribeSpotDatafeedSubscription" => plan!(
            Enumerate Region "$", keys(&["SpotDatafeedSubscription.OwnerId"])?, Paginator::None),
        "DescribeStaleSecurityGroups" => plan!(
            Expand Region "StaleSecurityGroupSet", keys(&["GroupId"])?, cursor("NextToken", "NextToken")?,
            bind: from_binding("VpcId", "DescribeVpcs", "VpcId")?),
        "DescribeTags" => plan!(
            Enumerate Region "Tags", keys(&["ResourceId", "Key"])?, cursor("NextToken", "NextToken")?),
        "DescribeTrafficMirrorFilterRules" => super::tagged_list("TrafficMirrorFilterRules", "TrafficMirrorFilterRuleId")?,
        "DescribeTrafficMirrorFilters" => super::tagged_list("TrafficMirrorFilters", "TrafficMirrorFilterId")?,
        "DescribeTrafficMirrorSessions" => super::tagged_list("TrafficMirrorSessions", "TrafficMirrorSessionId")?,
        "DescribeTrafficMirrorTargets" => super::tagged_list("TrafficMirrorTargets", "TrafficMirrorTargetId")?,
        "DescribeTransitGatewayAttachments" => super::tagged_list("TransitGatewayAttachments", "TransitGatewayAttachmentId")?,
    })
}
