use super::super::lowering::{cursor, from_binding, keys, operations, plan};
use super::super::path;
use crate::overlay::{Identity, IdentityField, NameError, OperationOverlay, Paginator};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "GetNetworkInsightsAccessScopeAnalysisFindings" => plan!(
            Expand Region "AnalysisFindings", keys(&["NetworkInsightsAccessScopeAnalysisId", "FindingId"])?, cursor("NextToken", "NextToken")?,
            bind: from_binding("NetworkInsightsAccessScopeAnalysisId", "DescribeNetworkInsightsAccessScopeAnalyses", "NetworkInsightsAccessScopeAnalysisId")?),
        "GetNetworkInsightsAccessScopeContent" => plan!(
            Expand Region "$", keys(&["NetworkInsightsAccessScopeContent.NetworkInsightsAccessScopeId"])?, Paginator::None,
            bind: from_binding("NetworkInsightsAccessScopeId", "DescribeNetworkInsightsAccessScopes", "NetworkInsightsAccessScopeId")?),
        "GetNetworkingFlexCostAllocationPolicyVersions" => plan!(
            Expand Region "FcaPolicyVersions", keys(&["FcaPolicyId", "Version"])?, Paginator::None,
            bind: from_binding("FcaPolicyId", "DescribeNetworkingFlexCostAllocationPolicies", "FcaPolicyId")?),
        "GetRouteServerAssociations" => plan!(
            Expand Region "RouteServerAssociations", keys(&["RouteServerId", "VpcId"])?, Paginator::None,
            bind: from_binding("RouteServerId", "DescribeRouteServers", "RouteServerId")?),
        "GetRouteServerPropagations" => plan!(
            Expand Region "RouteServerPropagations", keys(&["RouteServerId", "RouteTableId"])?, Paginator::None,
            bind: from_binding("RouteServerId", "DescribeRouteServers", "RouteServerId")?),
        "GetSecurityGroupsForVpc" => plan!(
            Expand Region "SecurityGroupForVpcs", keys(&["GroupId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            bind: from_binding("VpcId", "DescribeVpcs", "VpcId")?),
        "GetTransitGatewayAttachmentNatConfiguration" => plan!(Expand Region "$", keys(&["TransitGatewayAttachmentId"])?, Paginator::None,
            bind: from_binding("TransitGatewayAttachmentId", "DescribeTransitGatewayAttachments", "TransitGatewayAttachmentId")?),
        "GetTransitGatewayAttachmentPropagations" => plan!(
            Expand Region "TransitGatewayAttachmentPropagations", Identity::CorrelatedKey(vec![IdentityField::Request(path("TransitGatewayAttachmentId")?), IdentityField::Selected(path("TransitGatewayRouteTableId")?)]), cursor("NextToken", "NextToken")?,
            bind: from_binding("TransitGatewayAttachmentId", "DescribeTransitGatewayAttachments", "TransitGatewayAttachmentId")?),
    })
}
