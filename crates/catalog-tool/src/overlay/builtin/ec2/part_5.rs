use super::super::lowering::{cursor, from_binding, keys, operations, plan};
use super::super::path;
use crate::overlay::{FixedValue, NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "DescribeLaunchTemplates" => plan!(
            Enumerate Region "LaunchTemplates", keys(&["LaunchTemplateId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            fixed: [(path("IncludeManagedResources")?, FixedValue::Boolean(true))].into_iter().collect()),
        "DescribeLocalGatewayRouteTableVirtualInterfaceGroupAssociations" => super::tagged_list("LocalGatewayRouteTableVirtualInterfaceGroupAssociations", "LocalGatewayRouteTableVirtualInterfaceGroupAssociationId")?,
        "DescribeLocalGatewayRouteTableVpcAssociations" => super::tagged_list("LocalGatewayRouteTableVpcAssociations", "LocalGatewayRouteTableVpcAssociationId")?,
        "DescribeLocalGatewayRouteTables" => super::tagged_list("LocalGatewayRouteTables", "LocalGatewayRouteTableId")?,
        "DescribeLocalGatewayVirtualInterfaceGroups" => super::tagged_list("LocalGatewayVirtualInterfaceGroups", "LocalGatewayVirtualInterfaceGroupId")?,
        "DescribeLocalGatewayVirtualInterfaces" => super::tagged_list("LocalGatewayVirtualInterfaces", "LocalGatewayVirtualInterfaceId")?,
        "DescribeLocalGateways" => super::tagged_list("LocalGateways", "LocalGatewayId")?,
        "DescribeLockedSnapshots" => super::regional_list("Snapshots", "SnapshotId")?,
        "DescribeMacHosts" => super::regional_list("MacHosts", "HostId")?,
        "DescribeMacModificationTasks" => super::tagged_list("MacModificationTasks", "MacModificationTaskId")?,
        "DescribeManagedPrefixLists" => super::tagged_list("PrefixLists", "PrefixListId")?,
        "DescribeMetricCategories" => super::tagged_list("MetricCategories", "MetricCategoryId")?,
        "DescribeMovingAddresses" => super::regional_list("MovingAddressStatuses", "PublicIp")?,
        "DescribeNetworkInsightsAccessScopeAnalyses" => super::tagged_list("NetworkInsightsAccessScopeAnalyses", "NetworkInsightsAccessScopeAnalysisId")?,
        "DescribeNetworkInsightsAccessScopes" => super::tagged_list("NetworkInsightsAccessScopes", "NetworkInsightsAccessScopeId")?,
        "DescribeNetworkInsightsAnalyses" => plan!(
            Expand Region "NetworkInsightsAnalyses", keys(&["NetworkInsightsAnalysisId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            bind: from_binding("NetworkInsightsPathId", "DescribeNetworkInsightsPaths", "NetworkInsightsPathId")?),
        "DescribeNetworkInsightsPaths" => super::tagged_list("NetworkInsightsPaths", "NetworkInsightsPathId")?,
        "DescribeNetworkInterfacePermissions" => super::regional_list("NetworkInterfacePermissions", "NetworkInterfacePermissionId")?,
        "DescribeNetworkingFlexCostAllocationPolicies" => super::tagged_list("FlexCostAllocationPolicies", "FcaPolicyId")?,
    })
}
