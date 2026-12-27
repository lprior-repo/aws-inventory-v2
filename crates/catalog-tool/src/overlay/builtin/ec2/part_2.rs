use super::super::lowering::{cursor, from_binding, keys, operations, plan};
use super::super::path;
use crate::overlay::{NameError, OperationOverlay, Paginator};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "DescribeClientVpnConnections" => plan!(
            Expand Region "Connections", keys(&["ClientVpnEndpointId", "ConnectionId"])?, cursor("NextToken", "NextToken")?,
            bind: from_binding("ClientVpnEndpointId", "DescribeClientVpnEndpoints", "ClientVpnEndpointId")?),
        "DescribeClientVpnEndpoints" => plan!(
            Enumerate Region "ClientVpnEndpoints", keys(&["ClientVpnEndpointId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeClientVpnTargetNetworks" => plan!(
            Expand Region "ClientVpnTargetNetworks", keys(&["AssociationId"])?, cursor("NextToken", "NextToken")?,
            bind: from_binding("ClientVpnEndpointId", "DescribeClientVpnEndpoints", "ClientVpnEndpointId")?),
        "DescribeCoipPools" => plan!(
            Enumerate Region "CoipPools", keys(&["PoolId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            page_size: Some(255)),
        "DescribeCustomerGateways" => plan!(
            Enumerate Region "CustomerGateways", keys(&["CustomerGatewayId"])?, Paginator::None, tags: Some(path("Tags")?)),
        "DescribeDeclarativePoliciesReports" => plan!(
            Enumerate Region "Reports", keys(&["ReportId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeDhcpOptions" => plan!(
            Enumerate Region "DhcpOptions", keys(&["DhcpOptionsId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeEgressOnlyInternetGateways" => plan!(
            Enumerate Region "EgressOnlyInternetGateways", keys(&["EgressOnlyInternetGatewayId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeElasticGpus" => plan!(
            Enumerate Region "ElasticGpuSet", keys(&["ElasticGpuId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeExportImageTasks" => plan!(
            Enumerate Region "ExportImageTasks", keys(&["ExportImageTaskId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeExportTasks" => plan!(
            Enumerate Region "ExportTasks", keys(&["ExportTaskId"])?, Paginator::None, tags: Some(path("Tags")?)),
        "DescribeFastLaunchImages" => plan!(
            Enumerate Region "FastLaunchImages", keys(&["ImageId"])?, cursor("NextToken", "NextToken")?),
        "DescribeFastSnapshotRestores" => plan!(
            Enumerate Region "FastSnapshotRestores", keys(&["SnapshotId", "AvailabilityZone"])?, cursor("NextToken", "NextToken")?),
        "DescribeFlowLogs" => plan!(
            Enumerate Region "FlowLogs", keys(&["FlowLogId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
    })
}
