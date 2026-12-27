use super::super::lowering::{cursor, from_binding, keys, operations, plan};
use super::super::path;
use crate::overlay::{Identity, IdentityField, NameError, OperationOverlay, Paginator};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "GetClientVpnEndpointAuthorizationPolicy" => plan!(Expand Region "$", keys(&["ClientVpnEndpointId"])?, Paginator::None,
            bind: from_binding("ClientVpnEndpointId", "DescribeClientVpnEndpoints", "ClientVpnEndpointId")?),
        "GetDeclarativePoliciesReportSummary" => plan!(Expand Region "$", keys(&["ReportId"])?, Paginator::None,
            bind: from_binding("ReportId", "DescribeDeclarativePoliciesReports", "ReportId")?),
        "GetGroupsForCapacityReservation" => plan!(
            Expand Region "CapacityReservationGroups", Identity::CorrelatedKey(vec![IdentityField::Request(path("CapacityReservationId")?), IdentityField::Selected(path("GroupArn")?)]), cursor("NextToken", "NextToken")?,
            bind: from_binding("CapacityReservationId", "DescribeCapacityReservations", "CapacityReservationId")?),
    })
}
