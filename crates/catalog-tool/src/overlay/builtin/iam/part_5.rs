use super::super::lowering::{arn, from_binding, keys, operations, plan};
use super::super::{name, path};
use crate::overlay::{
    FixedValue, Identity, IdentityField, NameError, OperationOverlay, Paginator,
    ResourceProjection, Scope, TagEndpoint, TagEndpointParent, TagEndpointRequest,
    TagEndpointSelector,
};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "ListGroupPolicies" => plan!(Expand Account "PolicyNames", Identity::CorrelatedKey(vec![
                    IdentityField::Request(path("GroupName")?),
                    IdentityField::Selected(path("$")?),
                ]), super::marker_paginator()?,
            bind: from_binding("GroupName", "ListGroups", "GroupName")?),
        "ListGroups" => plan!(Enumerate Account "Groups", arn("Arn")?, super::marker_paginator()?,
            page_size: Some(1000)),
        "ListInstanceProfiles" => plan!(
            Enumerate Account "InstanceProfiles", arn("Arn")?, super::marker_paginator()?,
            exclude_response_members: vec![path(
                    "InstanceProfiles.Roles.AssumeRolePolicyDocument",
                )?],
            page_size: Some(1000)),
        "ListInstanceProfilesForRole" => plan!(Expand Account "InstanceProfiles", arn("Arn")?, super::marker_paginator()?,
            exclude_response_members: vec![path(
                    "InstanceProfiles.Roles.AssumeRolePolicyDocument",
                )?],
            bind: from_binding("RoleName", "ListRoles", "RoleName")?,
            page_size: Some(1000)),
        "ListMFADevices" => plan!(
            Expand Account "MFADevices", keys(&["SerialNumber"])?, super::marker_paginator()?,
            page_size: Some(1000),
            bind: from_binding("UserName", "ListUsers", "UserName")?),
        "ListOpenIDConnectProviders" => plan!(Enumerate Account "OpenIDConnectProviderList", arn("Arn")?, Paginator::None),
        "ListPolicies" => plan!(Enumerate Account "Policies", arn("Arn")?, super::marker_paginator()?,
            page_size: Some(1000),
            exclude_from_hash: vec![
                path("AttachmentCount")?,
                path("PermissionsBoundaryUsageCount")?,
            ],
            fixed: [
                    (path("Scope")?, FixedValue::String("Local".to_owned())),
                    (path("OnlyAttached")?, FixedValue::Boolean(false)),
                ]
                .into_iter()
                .collect()),
        "ListPolicyVersions" => plan!(Expand Account "Versions", Identity::CorrelatedKey(vec![
                    IdentityField::Request(path("PolicyArn")?),
                    IdentityField::Selected(path("VersionId")?),
                ]), super::marker_paginator()?,
            bind: from_binding("PolicyArn", "ListPolicies", "Arn")?,
            queryable: vec![path("VersionId")?]),
        "ListRolePolicies" => plan!(Expand Account "PolicyNames", Identity::CorrelatedKey(vec![
                    IdentityField::Request(path("RoleName")?),
                    IdentityField::Selected(path("$")?),
                ]), super::marker_paginator()?,
            bind: from_binding("RoleName", "ListRoles", "RoleName")?),
        "ListRoleTags" => TagEndpoint {
                parents: vec![TagEndpointParent {
                    operation: name("ListRoles")?,
                    request: TagEndpointRequest::Member {
                        input: path("RoleName")?,
                        parent: path("RoleName")?,
                    },
                }],
                selector: TagEndpointSelector::List {
                    path: path("Tags")?,
                    key: path("Key")?,
                    value: path("Value")?,
                },
            }
            .operation(Scope::Account, super::marker_paginator()?)?,
        "ListRoles" => plan!(Enumerate Account "Roles", arn("Arn")?, super::marker_paginator()?,
            projection: Some(ResourceProjection::IamTrustSummary(path(
                    "AssumeRolePolicyDocument",
                )?)),
            exclude_from_hash: vec![path("RoleLastUsed")?],
            queryable: vec![
                path("Arn")?,
                path("RoleName")?,
                path("PermissionsBoundary.PermissionsBoundaryArn")?,
            ],
            page_size: Some(1000)),
        "ListSAMLProviders" => plan!(Enumerate Account "SAMLProviderList", arn("Arn")?, Paginator::None),
    })
}
