use super::super::lowering::{arn, cursor, from_binding, keys, operations, plan};
use super::super::path;
use crate::overlay::{FixedValue, NameError, OperationOverlay, Paginator};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "ListAccountSettings" => plan!(
            Enumerate Region "settings", keys(&["principalArn", "name"])?, cursor("nextToken", "nextToken")?,
            page_size: Some(10),
            fixed: [(path("effectiveSettings")?, FixedValue::Boolean(true))].into_iter().collect()),
        "ListDaemonTaskDefinitions" => plan!(
            Enumerate Region "daemonTaskDefinitions", arn("arn")?, cursor("nextToken", "nextToken")?,
            fixed: [(path("maxResults")?, FixedValue::Integer(100))].into_iter().collect()),
        "ListGatewayClusterAssociations" => plan!(
            Enumerate Region "gatewayClusterAssociations", keys(&["gatewayArn", "clusterArn"])?, cursor("nextToken", "nextToken")?,
            page_size: Some(100)),
        "ListGatewayRoutes" => plan!(
            Enumerate Region "gatewayRoutes", arn("gatewayRouteArn")?, cursor("nextToken", "nextToken")?,
            page_size: Some(100)),
        "ListGateways" => plan!(
            Enumerate Region "gateways", arn("gatewayArn")?, cursor("nextToken", "nextToken")?,
            page_size: Some(100)),
        "DescribeGateway" => plan!(Expand Region "gateway", arn("gatewayArn")?, Paginator::None,
            tags: Some(path("tags")?),
            exclude_from_hash: vec![path("updatedAt")?],
            bind: from_binding("gateway", "ListGateways", "gatewayArn")?),
        "DescribeGatewayRoute" => plan!(Expand Region "gatewayRoute", arn("gatewayRouteArn")?, Paginator::None,
            bind: from_binding("gatewayRouteArn", "ListGatewayRoutes", "gatewayRouteArn")?),
        "DescribeDaemon" => plan!(Expand Region "daemon", arn("daemonArn")?, Paginator::None,
            exclude_from_hash: vec![path("updatedAt")?],
            bind: from_binding("daemonArn", "ListDaemons", "daemonArn")?),
        "ListAttributes" => plan!(
            Enumerate Region "attributes", keys(&["targetId", "name"])?, cursor("nextToken", "nextToken")?,
            page_size: Some(100),
            bind: from_binding("cluster", "ListClusters", "$")?,
            fixed: [(path("targetType")?, FixedValue::String("container-instance".to_owned()))].into_iter().collect()),
    })
}
