use super::super::lowering::{cursor, from_binding, keys, operations, plan};
use super::super::path;
use crate::overlay::{FixedValue, NameError, OperationOverlay, Paginator};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "DescribeSecurityGroupRules" => plan!(
            Enumerate Region "SecurityGroupRules", keys(&["SecurityGroupRuleId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeSecurityGroupVpcAssociations" => plan!(
            Enumerate Region "SecurityGroupVpcAssociations", keys(&["GroupId", "VpcId"])?, cursor("NextToken", "NextToken")?),
        "DescribeServiceLinkVirtualInterfaces" => plan!(
            Enumerate Region "ServiceLinkVirtualInterfaces", keys(&["ServiceLinkVirtualInterfaceId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeSnapshotTierStatus" => plan!(
            Enumerate Region "SnapshotTierStatuses", keys(&["SnapshotId"])?, cursor("NextToken", "NextToken")?),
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
        "DescribeTrafficMirrorFilterRules" => plan!(
            Enumerate Region "TrafficMirrorFilterRules", keys(&["TrafficMirrorFilterRuleId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeTrafficMirrorFilters" => plan!(
            Enumerate Region "TrafficMirrorFilters", keys(&["TrafficMirrorFilterId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeTrafficMirrorSessions" => plan!(
            Enumerate Region "TrafficMirrorSessions", keys(&["TrafficMirrorSessionId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeTrafficMirrorTargets" => plan!(
            Enumerate Region "TrafficMirrorTargets", keys(&["TrafficMirrorTargetId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeTransitGatewayAttachments" => plan!(
            Enumerate Region "TransitGatewayAttachments", keys(&["TransitGatewayAttachmentId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
    })
}
