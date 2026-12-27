use super::super::lowering::{arn, cursor, from_binding, keys, operations, plan};
use super::super::{name, path};
use crate::overlay::{
    Binding, ContextSource, FixedValue, Identity, IdentityField, NameError, OperationOverlay,
};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "ListAccessEntries" => plan!(
            Enumerate Region "accessEntries", keys(&["$"])?, cursor("nextToken", "nextToken")?,
            page_size: Some(100),
            bind: from_binding("clusterName", "ListClusters", "$")?),
        "ListAddons" => plan!(Enumerate Region "addons", keys(&["$"])?, cursor("nextToken", "nextToken")?,
            page_size: Some(100),
            bind: from_binding("clusterName", "ListClusters", "$")?),
        "ListAssociatedAccessPolicies" => plan!(
            Expand Region "associatedAccessPolicies", Identity::CorrelatedKey(vec![IdentityField::Request(path("clusterName")?), IdentityField::Request(path("principalArn")?), IdentityField::Selected(path("policyArn")?)]), cursor("nextToken", "nextToken")?,
            bind: [(path("clusterName")?, Binding::Context { operation: name("ListAccessEntries")?, source: ContextSource::Request, path: path("clusterName")? }), (path("principalArn")?, Binding::From { operation: name("ListAccessEntries")?, path: path("$")? })].into_iter().collect()),
        "ListCapabilities" => plan!(Expand Region "capabilities", arn("arn")?, cursor("nextToken", "nextToken")?,
            page_size: Some(5),
            bind: from_binding("clusterName", "ListClusters", "$")?),
        "ListCertificateAuthorities" => plan!(
            Expand Region "certificateAuthorities", Identity::CorrelatedKey(vec![IdentityField::Request(path("clusterName")?), IdentityField::Selected(path("id")?)]), cursor("nextToken", "nextToken")?,
            bind: from_binding("clusterName", "ListClusters", "$")?),
        "ListClusters" => plan!(
            Enumerate Region "clusters", Identity::Template("arn:{partition}:eks:{region}:{account}:cluster/{$}".to_owned()), cursor("nextToken", "nextToken")?,
            page_size: Some(5),
            fixed: [(path("include")?, FixedValue::Strings(vec!["all".to_owned()]))].into_iter().collect()),
        "ListEksAnywhereSubscriptions" => plan!(
            Enumerate Region "subscriptions", arn("arn")?, cursor("nextToken", "nextToken")?,
            exclude_response_members: vec![path("subscriptions.licenses.token")?]),
        "ListFargateProfiles" => plan!(
            Enumerate Region "fargateProfileNames", keys(&["$"])?, cursor("nextToken", "nextToken")?,
            page_size: Some(100),
            bind: from_binding("clusterName", "ListClusters", "$")?),
        "ListIdentityProviderConfigs" => plan!(
            Enumerate Region "identityProviderConfigs", keys(&["type", "name"])?, cursor("nextToken", "nextToken")?,
            page_size: Some(100),
            bind: from_binding("clusterName", "ListClusters", "$")?),
        "ListNodegroups" => plan!(
            Enumerate Region "nodegroups", keys(&["$"])?, cursor("nextToken", "nextToken")?,
            page_size: Some(100),
            bind: from_binding("clusterName", "ListClusters", "$")?),
        "ListPodIdentityAssociations" => plan!(
            Expand Region "associations", arn("associationArn")?, cursor("nextToken", "nextToken")?,
            page_size: Some(5),
            bind: from_binding("clusterName", "ListClusters", "$")?),
    })
}
