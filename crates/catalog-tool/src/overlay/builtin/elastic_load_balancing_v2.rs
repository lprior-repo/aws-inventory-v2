use super::lowering::{arn, cursor, from_binding, keys, operations, plan};
use super::path;
use crate::overlay::{FixedValue, Identity, IdentityField};

super::lowering::reviewed_service! {
    "elastic-load-balancing-v2", "2026-11-15", "Automated Sol model review";
    plans operations! {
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
    }?;
    deny {
        Content => [
            GetTrustStoreCaCertificatesBundle, GetTrustStoreRevocationContent,
        ],
        Mutating => [
            AddListenerCertificates, AddTags, AddTrustStoreRevocations, CreateListener,
            CreateLoadBalancer, CreateRule, CreateTargetGroup, CreateTrustStore, DeleteListener,
            DeleteLoadBalancer, DeleteRule, DeleteSharedTrustStoreAssociation, DeleteTargetGroup,
            DeleteTrustStore, DeregisterTargets, ModifyCapacityReservation, ModifyIpPools,
            ModifyListener, ModifyListenerAttributes, ModifyLoadBalancerAttributes, ModifyRule,
            ModifyTargetGroup, ModifyTargetGroupAttributes, ModifyTrustStore, RegisterTargets,
            RemoveListenerCertificates, RemoveTags, RemoveTrustStoreRevocations, SetIpAddressType,
            SetRulePriorities, SetSecurityGroups, SetSubnets,
        ],
        ReferenceData => [
            DescribeSSLPolicies,
        ],
    }
    defer {
        "DescribeCapacityReservation" => "DescribeCapacityReservationOutput has no LoadBalancerArn; binding DescribeLoadBalancers.LoadBalancerArn into the request is possible, but identity cannot reference that bound parent ARN for the singleton reservation configuration.",
        "DescribeListenerAttributes" => "Attributes contains only Key and Value and no ListenerArn; requires parent-input identity or listener-resource enrichment to avoid collisions across listeners.",
        "DescribeLoadBalancerAttributes" => "Attributes contains only Key and Value; identical keys occur on different load balancers. Requires request LoadBalancerArn in identity or enrichment of the parent resource rather than globally identifying an attribute by Key.",
        "DescribeTags" => "ResourceArns must cover load balancers, target groups, listeners, and rules; one from/path binding cannot union these sources or enrich their tags. Enabling only one ARN source would silently omit the others.",
        "DescribeTargetGroupAttributes" => "Attributes contains only Key and Value, without TargetGroupArn; requires identity using the request TargetGroupArn plus Key or enrichment of its parent target group to avoid cross-group collisions.",
        "DescribeTargetHealth" => "TargetHealthDescriptions lacks TargetGroupArn and TargetType. Requires bound parent ARN plus Target.Id and nullable Target.Port, Target.AvailabilityZone, Target.QuicServerId in identity, retained parent TargetType for instance/ip/lambda/alb relationships, and nullable composite-key support; item-only identity cannot preserve memberships across groups.",
        "GetResourcePolicy" => "Output contains only Policy and no ResourceArn. Requires request ResourceArn in singleton identity or parent trust-store policy enrichment; Policy text is mutable configuration, not a stable resource identity.",
    }
}
