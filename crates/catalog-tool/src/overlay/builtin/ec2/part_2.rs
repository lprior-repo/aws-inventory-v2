use super::super::lowering::{cursor, from_binding, keys, operations, plan};
use super::super::path;
use crate::overlay::{NameError, OperationOverlay, Paginator};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "DescribeClientVpnConnections" => plan!(
            Expand Region "Connections", keys(&["ClientVpnEndpointId", "ConnectionId"])?, cursor("NextToken", "NextToken")?,
            bind: from_binding("ClientVpnEndpointId", "DescribeClientVpnEndpoints", "ClientVpnEndpointId")?),
        "DescribeClientVpnEndpoints" => super::tagged_list("ClientVpnEndpoints", "ClientVpnEndpointId")?,
        "DescribeClientVpnTargetNetworks" => plan!(
            Expand Region "ClientVpnTargetNetworks", keys(&["AssociationId"])?, cursor("NextToken", "NextToken")?,
            bind: from_binding("ClientVpnEndpointId", "DescribeClientVpnEndpoints", "ClientVpnEndpointId")?),
        "DescribeCoipPools" => plan!(
            Enumerate Region "CoipPools", keys(&["PoolId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            page_size: Some(255)),
        "DescribeCustomerGateways" => plan!(
            Enumerate Region "CustomerGateways", keys(&["CustomerGatewayId"])?, Paginator::None, tags: Some(path("Tags")?)),
        "DescribeDeclarativePoliciesReports" => super::tagged_list("Reports", "ReportId")?,
        "DescribeDhcpOptions" => super::tagged_list("DhcpOptions", "DhcpOptionsId")?,
        "DescribeEgressOnlyInternetGateways" => super::tagged_list("EgressOnlyInternetGateways", "EgressOnlyInternetGatewayId")?,
        "DescribeElasticGpus" => super::tagged_list("ElasticGpuSet", "ElasticGpuId")?,
        "DescribeExportImageTasks" => super::tagged_list("ExportImageTasks", "ExportImageTaskId")?,
        "DescribeExportTasks" => plan!(
            Enumerate Region "ExportTasks", keys(&["ExportTaskId"])?, Paginator::None, tags: Some(path("Tags")?)),
        "DescribeFastLaunchImages" => super::regional_list("FastLaunchImages", "ImageId")?,
        "DescribeFastSnapshotRestores" => plan!(
            Enumerate Region "FastSnapshotRestores", keys(&["SnapshotId", "AvailabilityZone"])?, cursor("NextToken", "NextToken")?),
        "DescribeFlowLogs" => super::tagged_list("FlowLogs", "FlowLogId")?,
    })
}
