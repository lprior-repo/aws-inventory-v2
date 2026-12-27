use super::super::lowering::{cursor, keys, operations, plan};
use super::super::path;
use crate::overlay::{FixedValue, NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "DescribeTransitGatewayConnectPeers" => plan!(
            Enumerate Region "TransitGatewayConnectPeers", keys(&["TransitGatewayConnectPeerId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeTransitGatewayConnects" => plan!(
            Enumerate Region "TransitGatewayConnects", keys(&["TransitGatewayAttachmentId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeTransitGatewayMeteringPolicies" => plan!(
            Enumerate Region "TransitGatewayMeteringPolicies", keys(&["TransitGatewayMeteringPolicyId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeTransitGatewayMulticastDomains" => plan!(
            Enumerate Region "TransitGatewayMulticastDomains", keys(&["TransitGatewayMulticastDomainId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeTransitGatewayPeeringAttachments" => plan!(
            Enumerate Region "TransitGatewayPeeringAttachments", keys(&["TransitGatewayAttachmentId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeTransitGatewayPolicyTables" => plan!(
            Enumerate Region "TransitGatewayPolicyTables", keys(&["TransitGatewayPolicyTableId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeTransitGatewayRouteTableAnnouncements" => plan!(
            Enumerate Region "TransitGatewayRouteTableAnnouncements", keys(&["TransitGatewayRouteTableAnnouncementId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeTransitGatewayRouteTables" => plan!(
            Enumerate Region "TransitGatewayRouteTables", keys(&["TransitGatewayRouteTableId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeTransitGatewayVpcAttachments" => plan!(
            Enumerate Region "TransitGatewayVpcAttachments", keys(&["TransitGatewayAttachmentId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeTransitGateways" => plan!(
            Enumerate Region "TransitGateways", keys(&["TransitGatewayId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeTrunkInterfaceAssociations" => plan!(
            Enumerate Region "InterfaceAssociations", keys(&["AssociationId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeVerifiedAccessEndpoints" => plan!(
            Enumerate Region "VerifiedAccessEndpoints", keys(&["VerifiedAccessEndpointId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            page_size: Some(200)),
        "DescribeVerifiedAccessGroups" => plan!(
            Enumerate Region "VerifiedAccessGroups", keys(&["VerifiedAccessGroupId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            page_size: Some(200)),
        "DescribeVerifiedAccessInstanceLoggingConfigurations" => plan!(
            Enumerate Region "LoggingConfigurations", keys(&["VerifiedAccessInstanceId"])?, cursor("NextToken", "NextToken")?),
        "DescribeVerifiedAccessInstances" => plan!(
            Enumerate Region "VerifiedAccessInstances", keys(&["VerifiedAccessInstanceId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeVolumeStatus" => plan!(
            Enumerate Region "VolumeStatuses", keys(&["VolumeId"])?, cursor("NextToken", "NextToken")?,
            fixed: [(path("IncludeManagedResources")?, FixedValue::Boolean(true))].into_iter().collect()),
        "DescribeVolumesModifications" => plan!(
            Enumerate Region "VolumesModifications", keys(&["VolumeId"])?, cursor("NextToken", "NextToken")?,
            fixed: [(path("IncludeManagedResources")?, FixedValue::Boolean(true))].into_iter().collect()),
        "DescribeVpcBlockPublicAccessExclusions" => plan!(
            Enumerate Region "VpcBlockPublicAccessExclusions", keys(&["ExclusionId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            fixed: [(path("MaxResults")?, FixedValue::Integer(100))].into_iter().collect()),
    })
}
