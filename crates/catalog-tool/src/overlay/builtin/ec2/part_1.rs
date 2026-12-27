use super::super::lowering::{cursor, keys, operations, plan};
use super::super::path;
use crate::overlay::{NameError, OperationOverlay, Paginator};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "DescribeApplicationStatusChecks" => plan!(
            Enumerate Region "ApplicationStatusChecks", keys(&["ApplicationStatusCheckId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeBundleTasks" => plan!(Enumerate Region "BundleTasks", keys(&["BundleId"])?, Paginator::None,
            exclude_response_members: vec![
                path("BundleTasks.Storage.S3.UploadPolicy")?,
                path("BundleTasks.Storage.S3.UploadPolicySignature")?,
    ]),
        "DescribeByoipCidrs" => plan!(
            Enumerate Region "ByoipCidrs", keys(&["Cidr"])?, cursor("NextToken", "NextToken")?,
            page_size: Some(100)),
        "DescribeCapacityBlockStatus" => plan!(
            Enumerate Region "CapacityBlockStatuses", keys(&["CapacityBlockId"])?, cursor("NextToken", "NextToken")?),
        "DescribeCapacityBlocks" => plan!(
            Enumerate Region "CapacityBlocks", keys(&["CapacityBlockId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeCapacityManagerDataExports" => plan!(
            Enumerate Region "CapacityManagerDataExports", keys(&["CapacityManagerDataExportId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeCapacityReservationCancellationQuotes" => plan!(
            Enumerate Region "CapacityReservationCancellationQuotes", keys(&["CapacityReservationCancellationQuoteId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeCapacityReservationDateChangeQuotes" => plan!(
            Enumerate Region "CapacityReservationModificationQuotes", keys(&["CapacityReservationModificationQuoteId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeCapacityReservationFleets" => plan!(
            Enumerate Region "CapacityReservationFleets", keys(&["CapacityReservationFleetId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeCapacityReservationTopology" => plan!(
            Enumerate Region "CapacityReservations", keys(&["CapacityReservationId"])?, cursor("NextToken", "NextToken")?),
        "DescribeCapacityReservations" => plan!(
            Enumerate Region "CapacityReservations", keys(&["CapacityReservationId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeCarrierGateways" => plan!(
            Enumerate Region "CarrierGateways", keys(&["CarrierGatewayId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeClassicLinkInstances" => plan!(
            Enumerate Region "Instances", keys(&["InstanceId"])?, cursor("NextToken", "NextToken")?),
    })
}
