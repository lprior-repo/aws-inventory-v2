use super::super::lowering::{cursor, keys, operations, plan};
use super::super::path;
use crate::overlay::{FixedValue, NameError, OperationOverlay, Paginator};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "DescribeFpgaImages" => plan!(
            Enumerate Region "FpgaImages", keys(&["FpgaImageId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            fixed: [(path("Owners")?, FixedValue::Strings(vec!["self".to_owned()]))].into_iter().collect()),
        "DescribeHostReservations" => plan!(
            Enumerate Region "HostReservationSet", keys(&["HostReservationId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeHosts" => plan!(
            Enumerate Region "Hosts", keys(&["HostId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeIamInstanceProfileAssociations" => plan!(
            Enumerate Region "IamInstanceProfileAssociations", keys(&["AssociationId"])?, cursor("NextToken", "NextToken")?),
        "DescribeIdFormat" => plan!(Enumerate Region "Statuses", keys(&["Resource"])?, Paginator::None),
        "DescribeImageUsageReportEntries" => plan!(
            Enumerate Region "ImageUsageReportEntries", keys(&["ReportId", "AccountId", "ImageId", "ResourceType"])?, cursor("NextToken", "NextToken")?),
        "DescribeImageUsageReports" => plan!(
            Enumerate Region "ImageUsageReports", keys(&["ReportId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeImages" => plan!(
            Enumerate Region "Images", keys(&["ImageId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            fixed: [(path("Owners")?, FixedValue::Strings(vec!["self".to_owned()])), (path("IncludeDeprecated")?, FixedValue::Boolean(true)), (path("IncludeDisabled")?, FixedValue::Boolean(true))].into_iter().collect()),
        "DescribeInstanceConnectEndpoints" => plan!(
            Enumerate Region "InstanceConnectEndpoints", keys(&["InstanceConnectEndpointId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeInstanceCreditSpecifications" => plan!(
            Enumerate Region "InstanceCreditSpecifications", keys(&["InstanceId"])?, cursor("NextToken", "NextToken")?),
        "DescribeInstanceEventWindows" => plan!(
            Enumerate Region "InstanceEventWindows", keys(&["InstanceEventWindowId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?)),
        "DescribeInstanceImageMetadata" => plan!(
            Enumerate Region "InstanceImageMetadata", keys(&["InstanceId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
    })
}
