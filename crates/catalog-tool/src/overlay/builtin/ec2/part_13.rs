use super::super::lowering::{cursor, from_binding, keys, operations, plan};
use super::super::path;
use crate::overlay::{Identity, IdentityField, NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "GetTransitGatewayPolicyTableAssociations" => plan!(
            Expand Region "Associations", keys(&["TransitGatewayPolicyTableId", "TransitGatewayAttachmentId"])?, cursor("NextToken", "NextToken")?,
            bind: from_binding("TransitGatewayPolicyTableId", "DescribeTransitGatewayPolicyTables", "TransitGatewayPolicyTableId")?),
        "GetTransitGatewayPrefixListReferences" => plan!(
            Expand Region "TransitGatewayPrefixListReferences", keys(&["TransitGatewayRouteTableId", "PrefixListId"])?, cursor("NextToken", "NextToken")?,
            bind: from_binding("TransitGatewayRouteTableId", "DescribeTransitGatewayRouteTables", "TransitGatewayRouteTableId")?),
        "GetTransitGatewayRouteTableAssociations" => plan!(
            Expand Region "Associations", Identity::CorrelatedKey(vec![IdentityField::Request(path("TransitGatewayRouteTableId")?), IdentityField::Selected(path("TransitGatewayAttachmentId")?)]), cursor("NextToken", "NextToken")?,
            bind: from_binding("TransitGatewayRouteTableId", "DescribeTransitGatewayRouteTables", "TransitGatewayRouteTableId")?),
        "GetVpcResourcesBlockingEncryptionEnforcement" => plan!(
            Expand Region "NonCompliantResources", keys(&["Id"])?, cursor("NextToken", "NextToken")?,
            bind: from_binding("VpcId", "DescribeVpcs", "VpcId")?),
        "ListImagesInRecycleBin" => super::regional_list("Images", "ImageId")?,
        "ListSnapshotsInRecycleBin" => super::regional_list("Snapshots", "SnapshotId")?,
        "ListVolumesInRecycleBin" => super::regional_list("Volumes", "VolumeId")?,
    })
}
