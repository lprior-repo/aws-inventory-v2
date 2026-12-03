use super::super::lowering::{deferred, denied};
use super::super::{empty, name, path};
use crate::classes::DenyReason;
use crate::overlay::{
    Binding, FixedValue, Identity, IdentityField, ItemSelector, NameError, OperationOverlay,
    OverlayClass, Paginator, Scope, TokenPair,
};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListSSHPublicKeys",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("SSHPublicKeys")?),
                page_size: Some(1000),
                bind: [(
                    path("UserName")?,
                    Binding::From {
                        operation: name("ListUsers")?,
                        path: path("UserName")?,
                    },
                )]
                .into_iter()
                .collect(),
                identity: Some(Identity::Key(vec![
                    path("UserName")?,
                    path("SSHPublicKeyId")?,
                ])),
                paginator: Some(Paginator::Tokens {
                    pairs: vec![TokenPair {
                        input: path("Marker")?,
                        output: path("Marker")?,
                        optional: false,
                    }],
                    truncated: Some(path("IsTruncated")?),
                }),
                ..empty()
            },
        ),
        (
            "ListServerCertificateTags",
            deferred(
                "Tags contains only Key and Value. Requires owner identity from ListServerCertificates.ServerCertificateName and paginated tag merge into the certificate metadata record.",
            ),
        ),
        (
            "ListServerCertificates",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("ServerCertificateMetadataList")?),
                page_size: Some(1000),
                identity: Some(Identity::Arn(path("Arn")?)),
                paginator: Some(Paginator::Tokens {
                    pairs: vec![TokenPair {
                        input: path("Marker")?,
                        output: path("Marker")?,
                        optional: false,
                    }],
                    truncated: Some(path("IsTruncated")?),
                }),
                ..empty()
            },
        ),
        (
            "ListServiceSpecificCredentials",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("ServiceSpecificCredentials")?),
                fixed: [(path("AllUsers")?, FixedValue::Boolean(true))]
                    .into_iter()
                    .collect(),
                identity: Some(Identity::Key(vec![
                    path("UserName")?,
                    path("ServiceSpecificCredentialId")?,
                ])),
                queryable: vec![path("UserName")?, path("ServiceSpecificCredentialId")?],
                paginator: Some(Paginator::Tokens {
                    pairs: vec![TokenPair {
                        input: path("Marker")?,
                        output: path("Marker")?,
                        optional: false,
                    }],
                    truncated: Some(path("IsTruncated")?),
                }),
                ..empty()
            },
        ),
        ("ListSigningCertificates", denied(DenyReason::Content)),
        (
            "ListUserPolicies",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("PolicyNames")?),
                bind: [(
                    path("UserName")?,
                    Binding::From {
                        operation: name("ListUsers")?,
                        path: path("UserName")?,
                    },
                )]
                .into_iter()
                .collect(),
                identity: Some(Identity::CorrelatedKey(vec![
                    IdentityField::Request(path("UserName")?),
                    IdentityField::Selected(path("$")?),
                ])),
                paginator: Some(Paginator::Tokens {
                    pairs: vec![TokenPair {
                        input: path("Marker")?,
                        output: path("Marker")?,
                        optional: false,
                    }],
                    truncated: Some(path("IsTruncated")?),
                }),
                ..empty()
            },
        ),
        (
            "ListUserTags",
            deferred(
                "Tags contains only Key and Value. Requires owner identity from ListUsers.UserName and paginated tag merge into that user.",
            ),
        ),
        (
            "ListUsers",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("Users")?),
                page_size: Some(1000),
                exclude_from_hash: vec![path("PasswordLastUsed")?],
                identity: Some(Identity::Arn(path("Arn")?)),
                paginator: Some(Paginator::Tokens {
                    pairs: vec![TokenPair {
                        input: path("Marker")?,
                        output: path("Marker")?,
                        optional: false,
                    }],
                    truncated: Some(path("IsTruncated")?),
                }),
                ..empty()
            },
        ),
        (
            "ListVirtualMFADevices",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("VirtualMFADevices")?),
                identity: Some(Identity::Key(vec![path("SerialNumber")?])),
                exclude_response_members: vec![
                    path("VirtualMFADevices.Base32StringSeed")?,
                    path("VirtualMFADevices.QRCodePNG")?,
                ],
                page_size: Some(1000),
                paginator: Some(Paginator::Tokens {
                    pairs: vec![TokenPair {
                        input: path("Marker")?,
                        output: path("Marker")?,
                        optional: false,
                    }],
                    truncated: Some(path("IsTruncated")?),
                }),
                ..empty()
            },
        ),
        ("PutAccountProperties", denied(DenyReason::Mutating)),
        ("PutGroupPolicy", denied(DenyReason::Mutating)),
        ("PutRolePermissionsBoundary", denied(DenyReason::Mutating)),
        ("PutRolePolicy", denied(DenyReason::Mutating)),
        ("PutUserPermissionsBoundary", denied(DenyReason::Mutating)),
        ("PutUserPolicy", denied(DenyReason::Mutating)),
        ("RejectDelegationRequest", denied(DenyReason::Mutating)),
        (
            "RemoveClientIDFromOpenIDConnectProvider",
            denied(DenyReason::Mutating),
        ),
        (
            "RemoveRoleFromInstanceProfile",
            denied(DenyReason::Mutating),
        ),
        ("RemoveUserFromGroup", denied(DenyReason::Mutating)),
        (
            "ResetServiceSpecificCredential",
            denied(DenyReason::Mutating),
        ),
    ])
}
