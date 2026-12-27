use super::super::lowering::{cursor, from_binding, keys, operations, plan};
use super::super::{name, path};
use crate::overlay::{
    Binding, BindingTransform, FixedValue, Identity, IdentityField, NameError, OperationOverlay,
    Paginator, TokenPair,
};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "GetTrafficPolicyInstance" => plan!(Expand Account "TrafficPolicyInstance", keys(&["Id"])?, Paginator::None,
            quota_group: Some("route53".to_owned()),
            queryable: vec![path("Id")?, path("HostedZoneId")?, path("TrafficPolicyId")?, path("TrafficPolicyVersion")?, path("TrafficPolicyType")?],
            bind: from_binding("Id", "ListTrafficPolicyInstances", "Id")?),
        "ListCidrLocations" => plan!(Expand Account "CidrLocations", Identity::CorrelatedKey(vec![
            IdentityField::Request(path("CollectionId")?),
            IdentityField::Selected(path("LocationName")?),
        ]), cursor("NextToken", "NextToken")?,
            quota_group: Some("route53".to_owned()),
            bind: from_binding("CollectionId", "ListCidrCollections", "Id")?),
        "ListHostedZonesByName" => plan!(
            Enumerate Account "HostedZones", keys(&["Id"])?, Paginator::Tokens { pairs: vec![TokenPair { input: path("DNSName")?, output: path("NextDNSName")?, optional: false }, TokenPair { input: path("HostedZoneId")?, output: path("NextHostedZoneId")?, optional: false }], truncated: Some(path("IsTruncated")?) },
            quota_group: Some("route53".to_owned()),
            queryable: vec![path("Id")?, path("Name")?, path("Config.PrivateZone")?],
            fixed: [(path("MaxItems")?, FixedValue::Integer(5))].into_iter().collect()),
        "ListReusableDelegationSets" => plan!(
            Enumerate Account "DelegationSets", keys(&["Id"])?, Paginator::Tokens { pairs: vec![TokenPair { input: path("Marker")?, output: path("NextMarker")?, optional: false }], truncated: Some(path("IsTruncated")?) },
            quota_group: Some("route53".to_owned()),
            queryable: vec![path("Id")?, path("NameServers")?],
            fixed: [(path("MaxItems")?, FixedValue::Integer(5))].into_iter().collect()),
        "ListTrafficPolicies" => plan!(
            Enumerate Account "TrafficPolicySummaries", keys(&["Id"])?, Paginator::Tokens { pairs: vec![TokenPair { input: path("TrafficPolicyIdMarker")?, output: path("TrafficPolicyIdMarker")?, optional: false }], truncated: Some(path("IsTruncated")?) },
            quota_group: Some("route53".to_owned()),
            queryable: vec![path("Id")?, path("Name")?, path("Type")?, path("LatestVersion")?, path("TrafficPolicyCount")?],
            fixed: [(path("MaxItems")?, FixedValue::Integer(5))].into_iter().collect()),
        "ListTrafficPolicyInstances" => plan!(
            Enumerate Account "TrafficPolicyInstances", keys(&["Id"])?, Paginator::Tokens { pairs: vec![TokenPair { input: path("HostedZoneIdMarker")?, output: path("HostedZoneIdMarker")?, optional: false }, TokenPair { input: path("TrafficPolicyInstanceNameMarker")?, output: path("TrafficPolicyInstanceNameMarker")?, optional: true }, TokenPair { input: path("TrafficPolicyInstanceTypeMarker")?, output: path("TrafficPolicyInstanceTypeMarker")?, optional: true }], truncated: Some(path("IsTruncated")?) },
            quota_group: Some("route53".to_owned()),
            queryable: vec![path("Id")?, path("HostedZoneId")?, path("Name")?, path("TrafficPolicyId")?, path("TrafficPolicyVersion")?, path("TrafficPolicyType")?],
            fixed: [(path("MaxItems")?, FixedValue::Integer(5))].into_iter().collect()),
        "ListTrafficPolicyInstancesByHostedZone" => plan!(
            Expand Account "TrafficPolicyInstances", keys(&["Id"])?, Paginator::Tokens { pairs: vec![
            TokenPair { input: path("TrafficPolicyInstanceNameMarker")?, output: path("TrafficPolicyInstanceNameMarker")?, optional: false },
            TokenPair { input: path("TrafficPolicyInstanceTypeMarker")?, output: path("TrafficPolicyInstanceTypeMarker")?, optional: true },
        ], truncated: Some(path("IsTruncated")?) },
            quota_group: Some("route53".to_owned()),
            queryable: vec![path("Id")?, path("HostedZoneId")?, path("Name")?, path("TrafficPolicyId")?, path("TrafficPolicyVersion")?, path("TrafficPolicyType")?],
            bind: [(path("HostedZoneId")?, Binding::Transformed {
            binding: Box::new(Binding::From { operation: name("ListHostedZones")?, path: path("Id")? }),
            transform: BindingTransform::StripPrefix("/hostedzone/".to_owned()),
        })].into_iter().collect(),
            fixed: [(path("MaxItems")?, FixedValue::Integer(5))].into_iter().collect()),
        "ListTrafficPolicyInstancesByPolicy" => plan!(
            Expand Account "TrafficPolicyInstances", keys(&["Id"])?, Paginator::Tokens { pairs: vec![TokenPair { input: path("HostedZoneIdMarker")?, output: path("HostedZoneIdMarker")?, optional: false }, TokenPair { input: path("TrafficPolicyInstanceNameMarker")?, output: path("TrafficPolicyInstanceNameMarker")?, optional: true }, TokenPair { input: path("TrafficPolicyInstanceTypeMarker")?, output: path("TrafficPolicyInstanceTypeMarker")?, optional: true }], truncated: Some(path("IsTruncated")?) },
            quota_group: Some("route53".to_owned()),
            queryable: vec![path("Id")?, path("HostedZoneId")?, path("Name")?, path("TrafficPolicyId")?, path("TrafficPolicyVersion")?, path("TrafficPolicyType")?],
            bind: [(path("TrafficPolicyId")?, Binding::From { operation: name("ListTrafficPolicyInstances")?, path: path("TrafficPolicyId")? }), (path("TrafficPolicyVersion")?, Binding::From { operation: name("ListTrafficPolicyInstances")?, path: path("TrafficPolicyVersion")? })].into_iter().collect(),
            fixed: [(path("MaxItems")?, FixedValue::Integer(5))].into_iter().collect()),
    })
}
