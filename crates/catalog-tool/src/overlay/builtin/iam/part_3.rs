use super::super::lowering::{arn, from_binding, keys, operations, plan};
use super::super::path;
use crate::overlay::{NameError, OperationOverlay, Paginator};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "GetInstanceProfile" => plan!(Expand Account "InstanceProfile", arn("Arn")?, Paginator::None,
            exclude_response_members: vec![path(
                    "InstanceProfile.Roles.AssumeRolePolicyDocument",
                )?],
            tags: Some(path("Tags")?),
            bind: from_binding("InstanceProfileName", "ListInstanceProfiles", "InstanceProfileName")?),
        "GetLoginProfile" => plan!(Expand Account "$", keys(&["LoginProfile.UserName"])?, Paginator::None,
            bind: from_binding("UserName", "ListUsers", "UserName")?),
    })
}
