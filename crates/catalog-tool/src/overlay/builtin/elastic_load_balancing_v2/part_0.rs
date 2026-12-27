use super::super::lowering::{arn, cursor, from_binding, keys, operations, plan};
use super::super::path;
use crate::overlay::{FixedValue, Identity, IdentityField, NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "DescribeAccountLimits" => plan!(Enumerate Region "Limits", keys(&["Name"])?, cursor("Marker", "NextMarker")?,
            fixed: [(path("PageSize")?, FixedValue::Integer(400))].into_iter().collect()),
        "DescribeLoadBalancers" => plan!(
            Enumerate Region "LoadBalancers", arn("LoadBalancerArn")?, cursor("Marker", "NextMarker")?,
            fixed: [(path("PageSize")?, FixedValue::Integer(400))].into_iter().collect()),
        "DescribeTargetGroups" => plan!(
            Enumerate Region "TargetGroups", arn("TargetGroupArn")?, cursor("Marker", "NextMarker")?,
            fixed: [(path("PageSize")?, FixedValue::Integer(400))].into_iter().collect()),
        "DescribeTrustStores" => plan!(
            Enumerate Region "TrustStores", arn("TrustStoreArn")?, cursor("Marker", "NextMarker")?,
            page_size: Some(400)),
        "DescribeListenerCertificates" => plan!(
            Expand Region "Certificates", Identity::CorrelatedKey(vec![IdentityField::Request(path("ListenerArn")?), IdentityField::Selected(path("CertificateArn")?), IdentityField::Selected(path("IsDefault")?)]), cursor("Marker", "NextMarker")?,
            bind: from_binding("ListenerArn", "DescribeListeners", "ListenerArn")?),
        "DescribeListeners" => plan!(
            Enumerate Region "Listeners", arn("ListenerArn")?, cursor("Marker", "NextMarker")?,
            fixed: [(path("PageSize")?, FixedValue::Integer(400))].into_iter().collect(),
            exclude_response_members: vec![path("Listeners.DefaultActions.AuthenticateOidcConfig.ClientSecret")?],
            bind: from_binding("LoadBalancerArn", "DescribeLoadBalancers", "LoadBalancerArn")?),
        "DescribeRules" => plan!(Enumerate Region "Rules", arn("RuleArn")?, cursor("Marker", "NextMarker")?,
            fixed: [(path("PageSize")?, FixedValue::Integer(400))].into_iter().collect(),
            exclude_response_members: vec![path("Rules.Actions.AuthenticateOidcConfig.ClientSecret")?],
            bind: from_binding("ListenerArn", "DescribeListeners", "ListenerArn")?),
        "DescribeTrustStoreAssociations" => plan!(
            Expand Region "TrustStoreAssociations", Identity::CorrelatedKey(vec![IdentityField::Request(path("TrustStoreArn")?), IdentityField::Selected(path("ResourceArn")?)]), cursor("Marker", "NextMarker")?,
            page_size: Some(400),
            bind: from_binding("TrustStoreArn", "DescribeTrustStores", "TrustStoreArn")?),
        "DescribeTrustStoreRevocations" => plan!(
            Expand Region "TrustStoreRevocations", Identity::CorrelatedKey(vec![IdentityField::Request(path("TrustStoreArn")?), IdentityField::SelectedInteger { path: path("RevocationId")?, minimum: 0, maximum: i64::MAX }]), cursor("Marker", "NextMarker")?,
            page_size: Some(400),
            bind: from_binding("TrustStoreArn", "DescribeTrustStores", "TrustStoreArn")?),
    })
}
