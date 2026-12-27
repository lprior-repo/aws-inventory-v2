use super::super::lowering::{arn, from_binding, keys, operations, plan};
use super::super::path;
use crate::overlay::{NameError, OperationOverlay, Paginator, ResourceProjection};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "GetPolicy" => plan!(Expand Account "Policy", arn("Arn")?, Paginator::None,
            exclude_from_hash: vec![
                path("AttachmentCount")?,
                path("PermissionsBoundaryUsageCount")?,
            ],
            tags: Some(path("Tags")?),
            bind: from_binding("PolicyArn", "ListPolicies", "Arn")?),
        "GetRole" => plan!(Expand Account "Role", arn("Arn")?, Paginator::None,
            projection: Some(ResourceProjection::IamTrustSummary(path(
                    "AssumeRolePolicyDocument",
                )?)),
            exclude_from_hash: vec![path("RoleLastUsed")?],
            tags: Some(path("Tags")?),
            queryable: vec![
                path("Arn")?,
                path("RoleName")?,
                path("PermissionsBoundary.PermissionsBoundaryArn")?,
            ],
            bind: from_binding("RoleName", "ListRoles", "RoleName")?),
        "GetUser" => plan!(Expand Account "User", arn("Arn")?, Paginator::None,
            exclude_from_hash: vec![path("PasswordLastUsed")?],
            tags: Some(path("Tags")?),
            bind: from_binding("UserName", "ListUsers", "UserName")?),
        "ListAccessKeys" => plan!(
            Expand Account "AccessKeyMetadata", keys(&["AccessKeyId"])?, super::marker_paginator()?,
            page_size: Some(1000),
            bind: from_binding("UserName", "ListUsers", "UserName")?),
        "ListAccountAliases" => plan!(
            Enumerate Account "AccountAliases", keys(&["$"])?, super::marker_paginator()?),
    })
}
