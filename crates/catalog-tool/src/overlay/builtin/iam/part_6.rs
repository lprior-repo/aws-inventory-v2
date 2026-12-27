use super::super::lowering::{arn, from_binding, keys, operations, plan};
use super::super::path;
use crate::overlay::{FixedValue, Identity, IdentityField, NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "ListSSHPublicKeys" => plan!(
            Expand Account "SSHPublicKeys", keys(&["UserName", "SSHPublicKeyId"])?, super::marker_paginator()?,
            page_size: Some(1000),
            bind: from_binding("UserName", "ListUsers", "UserName")?),
        "ListServerCertificates" => plan!(
            Enumerate Account "ServerCertificateMetadataList", arn("Arn")?, super::marker_paginator()?,
            page_size: Some(1000)),
        "ListServiceSpecificCredentials" => plan!(
            Enumerate Account "ServiceSpecificCredentials", keys(&["UserName", "ServiceSpecificCredentialId"])?, super::marker_paginator()?,
            fixed: [(path("AllUsers")?, FixedValue::Boolean(true))]
                    .into_iter()
                    .collect(),
            queryable: vec![path("UserName")?, path("ServiceSpecificCredentialId")?]),
        "ListUserPolicies" => plan!(Expand Account "PolicyNames", Identity::CorrelatedKey(vec![
                    IdentityField::Request(path("UserName")?),
                    IdentityField::Selected(path("$")?),
                ]), super::marker_paginator()?,
            bind: from_binding("UserName", "ListUsers", "UserName")?),
        "ListUsers" => plan!(Enumerate Account "Users", arn("Arn")?, super::marker_paginator()?,
            page_size: Some(1000),
            exclude_from_hash: vec![path("PasswordLastUsed")?]),
        "ListVirtualMFADevices" => plan!(
            Enumerate Account "VirtualMFADevices", keys(&["SerialNumber"])?, super::marker_paginator()?,
            exclude_response_members: vec![
                path("VirtualMFADevices.Base32StringSeed")?,
                path("VirtualMFADevices.QRCodePNG")?,
            ],
            page_size: Some(1000)),
    })
}
