use super::super::lowering::{cursor, keys, operations, plan};
use super::super::path;
use crate::overlay::{FixedValue, NameError, OperationOverlay, Paginator};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "DescribeFpgaImages" => plan!(
            Enumerate Region "FpgaImages", keys(&["FpgaImageId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            fixed: [(path("Owners")?, FixedValue::Strings(vec!["self".to_owned()]))].into_iter().collect()),
        "DescribeHostReservations" => super::tagged_list("HostReservationSet", "HostReservationId")?,
        "DescribeHosts" => super::tagged_list("Hosts", "HostId")?,
        "DescribeIamInstanceProfileAssociations" => super::regional_list("IamInstanceProfileAssociations", "AssociationId")?,
        "DescribeIdFormat" => plan!(Enumerate Region "Statuses", keys(&["Resource"])?, Paginator::None),
        "DescribeImageUsageReportEntries" => plan!(
            Enumerate Region "ImageUsageReportEntries", keys(&["ReportId", "AccountId", "ImageId", "ResourceType"])?, cursor("NextToken", "NextToken")?),
        "DescribeImageUsageReports" => super::tagged_list("ImageUsageReports", "ReportId")?,
        "DescribeImages" => plan!(
            Enumerate Region "Images", keys(&["ImageId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            fixed: [(path("Owners")?, FixedValue::Strings(vec!["self".to_owned()])), (path("IncludeDeprecated")?, FixedValue::Boolean(true)), (path("IncludeDisabled")?, FixedValue::Boolean(true))].into_iter().collect()),
        "DescribeInstanceConnectEndpoints" => super::tagged_list("InstanceConnectEndpoints", "InstanceConnectEndpointId")?,
        "DescribeInstanceCreditSpecifications" => super::regional_list("InstanceCreditSpecifications", "InstanceId")?,
        "DescribeInstanceEventWindows" => super::tagged_list("InstanceEventWindows", "InstanceEventWindowId")?,
        "DescribeInstanceImageMetadata" => super::tagged_list("InstanceImageMetadata", "InstanceId")?,
    })
}
