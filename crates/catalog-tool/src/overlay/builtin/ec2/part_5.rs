use super::super::lowering::{cursor, from_binding, keys, operations, plan};
use super::super::path;
use crate::overlay::{FixedValue, NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "DescribeLaunchTemplates" => plan!(
            Enumerate Region "LaunchTemplates", keys(&["LaunchTemplateId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            fixed: [(path("IncludeManagedResources")?, FixedValue::Boolean(true))].into_iter().collect()),
        "DescribeLocalGatewayRouteTableVirtualInterfaceGroupAssociations" => plan!(
            Enumerate Region "LocalGatewayRouteTableVirtualInterfaceGroupAssociations", keys(&["LocalGatewayRouteTableVirtualInterfaceGroupAssociationId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeLocalGatewayRouteTableVpcAssociations" => plan!(
            Enumerate Region "LocalGatewayRouteTableVpcAssociations", keys(&["LocalGatewayRouteTableVpcAssociationId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeLocalGatewayRouteTables" => plan!(
            Enumerate Region "LocalGatewayRouteTables", keys(&["LocalGatewayRouteTableId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeLocalGatewayVirtualInterfaceGroups" => plan!(
            Enumerate Region "LocalGatewayVirtualInterfaceGroups", keys(&["LocalGatewayVirtualInterfaceGroupId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeLocalGatewayVirtualInterfaces" => plan!(
            Enumerate Region "LocalGatewayVirtualInterfaces", keys(&["LocalGatewayVirtualInterfaceId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeLocalGateways" => plan!(
            Enumerate Region "LocalGateways", keys(&["LocalGatewayId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeLockedSnapshots" => plan!(
            Enumerate Region "Snapshots", keys(&["SnapshotId"])?, cursor("NextToken", "NextToken")?),
        "DescribeMacHosts" => plan!(
            Enumerate Region "MacHosts", keys(&["HostId"])?, cursor("NextToken", "NextToken")?),
        "DescribeMacModificationTasks" => plan!(
            Enumerate Region "MacModificationTasks", keys(&["MacModificationTaskId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeManagedPrefixLists" => plan!(
            Enumerate Region "PrefixLists", keys(&["PrefixListId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeMetricCategories" => plan!(
            Enumerate Region "MetricCategories", keys(&["MetricCategoryId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeMovingAddresses" => plan!(
            Enumerate Region "MovingAddressStatuses", keys(&["PublicIp"])?, cursor("NextToken", "NextToken")?),
        "DescribeNetworkInsightsAccessScopeAnalyses" => plan!(
            Enumerate Region "NetworkInsightsAccessScopeAnalyses", keys(&["NetworkInsightsAccessScopeAnalysisId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeNetworkInsightsAccessScopes" => plan!(
            Enumerate Region "NetworkInsightsAccessScopes", keys(&["NetworkInsightsAccessScopeId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeNetworkInsightsAnalyses" => plan!(
            Expand Region "NetworkInsightsAnalyses", keys(&["NetworkInsightsAnalysisId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            bind: from_binding("NetworkInsightsPathId", "DescribeNetworkInsightsPaths", "NetworkInsightsPathId")?),
        "DescribeNetworkInsightsPaths" => plan!(
            Enumerate Region "NetworkInsightsPaths", keys(&["NetworkInsightsPathId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeNetworkInterfacePermissions" => plan!(
            Enumerate Region "NetworkInterfacePermissions", keys(&["NetworkInterfacePermissionId"])?, cursor("NextToken", "NextToken")?),
        "DescribeNetworkingFlexCostAllocationPolicies" => plan!(
            Enumerate Region "FlexCostAllocationPolicies", keys(&["FcaPolicyId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
    })
}
