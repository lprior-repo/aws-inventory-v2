use super::super::lowering::{cursor, keys, operations, plan};
use super::super::path;
use crate::overlay::{NameError, OperationOverlay, Paginator};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "DescribeApplicationStatusChecks" => super::tagged_list("ApplicationStatusChecks", "ApplicationStatusCheckId")?,
        "DescribeBundleTasks" => plan!(Enumerate Region "BundleTasks", keys(&["BundleId"])?, Paginator::None,
            exclude_response_members: vec![
                path("BundleTasks.Storage.S3.UploadPolicy")?,
                path("BundleTasks.Storage.S3.UploadPolicySignature")?,
    ]),
        "DescribeByoipCidrs" => plan!(
            Enumerate Region "ByoipCidrs", keys(&["Cidr"])?, cursor("NextToken", "NextToken")?,
            page_size: Some(100)),
        "DescribeCapacityBlockStatus" => super::regional_list("CapacityBlockStatuses", "CapacityBlockId")?,
        "DescribeCapacityBlocks" => super::tagged_list("CapacityBlocks", "CapacityBlockId")?,
        "DescribeCapacityManagerDataExports" => super::tagged_list("CapacityManagerDataExports", "CapacityManagerDataExportId")?,
        "DescribeCapacityReservationCancellationQuotes" => super::tagged_list("CapacityReservationCancellationQuotes", "CapacityReservationCancellationQuoteId")?,
        "DescribeCapacityReservationDateChangeQuotes" => super::tagged_list("CapacityReservationModificationQuotes", "CapacityReservationModificationQuoteId")?,
        "DescribeCapacityReservationFleets" => super::tagged_list("CapacityReservationFleets", "CapacityReservationFleetId")?,
        "DescribeCapacityReservationTopology" => super::regional_list("CapacityReservations", "CapacityReservationId")?,
        "DescribeCapacityReservations" => super::tagged_list("CapacityReservations", "CapacityReservationId")?,
        "DescribeCarrierGateways" => super::tagged_list("CarrierGateways", "CarrierGatewayId")?,
        "DescribeClassicLinkInstances" => super::regional_list("Instances", "InstanceId")?,
    })
}
