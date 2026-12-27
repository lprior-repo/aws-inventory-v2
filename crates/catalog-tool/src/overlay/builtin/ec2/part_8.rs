use super::super::lowering::{cursor, keys, operations, plan};
use super::super::path;
use crate::overlay::{FixedValue, NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "DescribeTransitGatewayConnectPeers" => super::tagged_list("TransitGatewayConnectPeers", "TransitGatewayConnectPeerId")?,
        "DescribeTransitGatewayConnects" => super::tagged_list("TransitGatewayConnects", "TransitGatewayAttachmentId")?,
        "DescribeTransitGatewayMeteringPolicies" => super::tagged_list("TransitGatewayMeteringPolicies", "TransitGatewayMeteringPolicyId")?,
        "DescribeTransitGatewayMulticastDomains" => super::tagged_list("TransitGatewayMulticastDomains", "TransitGatewayMulticastDomainId")?,
        "DescribeTransitGatewayPeeringAttachments" => super::tagged_list("TransitGatewayPeeringAttachments", "TransitGatewayAttachmentId")?,
        "DescribeTransitGatewayPolicyTables" => super::tagged_list("TransitGatewayPolicyTables", "TransitGatewayPolicyTableId")?,
        "DescribeTransitGatewayRouteTableAnnouncements" => super::tagged_list("TransitGatewayRouteTableAnnouncements", "TransitGatewayRouteTableAnnouncementId")?,
        "DescribeTransitGatewayRouteTables" => super::tagged_list("TransitGatewayRouteTables", "TransitGatewayRouteTableId")?,
        "DescribeTransitGatewayVpcAttachments" => super::tagged_list("TransitGatewayVpcAttachments", "TransitGatewayAttachmentId")?,
        "DescribeTransitGateways" => super::tagged_list("TransitGateways", "TransitGatewayId")?,
        "DescribeTrunkInterfaceAssociations" => super::tagged_list("InterfaceAssociations", "AssociationId")?,
        "DescribeVerifiedAccessEndpoints" => plan!(
            Enumerate Region "VerifiedAccessEndpoints", keys(&["VerifiedAccessEndpointId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            page_size: Some(200)),
        "DescribeVerifiedAccessGroups" => plan!(
            Enumerate Region "VerifiedAccessGroups", keys(&["VerifiedAccessGroupId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            page_size: Some(200)),
        "DescribeVerifiedAccessInstanceLoggingConfigurations" => super::regional_list("LoggingConfigurations", "VerifiedAccessInstanceId")?,
        "DescribeVerifiedAccessInstances" => super::tagged_list("VerifiedAccessInstances", "VerifiedAccessInstanceId")?,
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
