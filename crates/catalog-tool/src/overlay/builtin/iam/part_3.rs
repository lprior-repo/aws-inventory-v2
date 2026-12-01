use super::super::lowering::{deferred, denied};
use super::super::{empty, name, path};
use crate::classes::DenyReason;
use crate::overlay::{
    Binding, Identity, ItemSelector, NameError, OperationOverlay, OverlayClass, Paginator, Scope,
};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GenerateOrganizationsAccessReport",
            denied(DenyReason::Mutating),
        ),
        (
            "GenerateServiceLastAccessedDetails",
            denied(DenyReason::Mutating),
        ),
        (
            "GetAccessKeyLastUsed",
            deferred(
                "The output omits the required AccessKeyId identity. Bind AccessKeyId from ListAccessKeys.AccessKeyId after shared input-context identity and parent metadata merge are available; exclude AccessKeyLastUsed.LastUsedDate from configuration hashing.",
            ),
        ),
        (
            "GetAccountAuthorizationDetails",
            deferred(
                "UserDetailList, GroupDetailList, RoleDetailList and Policies require multiple typed item selections and relationship extraction; embedded URL-encoded inline, managed and trust policies require bounded model-driven decoding and sanitization before adapter-equivalent publication.",
            ),
        ),
        (
            "GetAccountPasswordPolicy",
            deferred(
                "PasswordPolicy contains safe account configuration but no account identifier. Requires context-account singleton identity and account-record enrichment, neither expressible by output-only identity paths.",
            ),
        ),
        (
            "GetAccountProperties",
            deferred(
                "Properties is a map of Namespace/PropertyName to values, with no account identifier. Requires context-account singleton identity and preservation of map keys for typed account configuration.",
            ),
        ),
        (
            "GetAccountSummary",
            deferred(
                "SummaryMap contains mutable usage counts and quotas, not an output account identifier. Requires context-account identity and per-counter hash exclusions before account metadata enrichment.",
            ),
        ),
        (
            "GetContextKeysForCustomPolicy",
            denied(DenyReason::ReferenceData),
        ),
        (
            "GetContextKeysForPrincipalPolicy",
            deferred(
                "PolicySourceArn must fan in user, group and role ARN sources; ContextKeyNames is a scalar list requiring principal-qualified scalar identity. One-source bindings and output-only identity cannot encode that analysis result.",
            ),
        ),
        ("GetCredentialReport", denied(DenyReason::Content)),
        (
            "GetDelegationRequest",
            deferred(
                "DelegationRequest includes RequestMessage, Notes and RejectionReason user-authored message content; no response projection exists to persist only delegation configuration metadata.",
            ),
        ),
        (
            "GetGroup",
            deferred(
                "Group is sibling metadata and Users is a paginated member list. Requires group-user membership edges and preservation of the input/group identity on each selected user; selecting Users alone loses the membership relationship.",
            ),
        ),
        (
            "GetGroupPolicy",
            deferred(
                "GroupName and PolicyName identify the inline configuration, but PolicyDocument is URL-encoded policy text. Requires bounded policy decoding and reviewed relation extraction rather than retaining opaque runtime JSON policy strings.",
            ),
        ),
        ("GetHumanReadableSummary", denied(DenyReason::Content)),
        (
            "GetInstanceProfile",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("InstanceProfile")?),
                identity: Some(Identity::Arn(path("Arn")?)),
                exclude_response_members: vec![path(
                    "InstanceProfile.Roles.AssumeRolePolicyDocument",
                )?],
                tags: Some(path("Tags")?),
                bind: [(
                    path("InstanceProfileName")?,
                    Binding::From {
                        operation: name("ListInstanceProfiles")?,
                        path: path("InstanceProfileName")?,
                    },
                )]
                .into_iter()
                .collect(),
                paginator: Some(Paginator::None),
                ..empty()
            },
        ),
        (
            "GetLoginProfile",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("$")?),
                bind: [(
                    path("UserName")?,
                    Binding::From {
                        operation: name("ListUsers")?,
                        path: path("UserName")?,
                    },
                )]
                .into_iter()
                .collect(),
                identity: Some(Identity::Key(vec![path("LoginProfile.UserName")?])),
                paginator: Some(Paginator::None),
                ..empty()
            },
        ),
        (
            "GetMFADevice",
            deferred(
                "GetMFADevice accepts only FIDO security-key ARNs, while ListMFADevices.SerialNumber also includes virtual-device ARNs and hardware serial numbers. Requires a generic device-kind eligibility predicate before binding SerialNumber and UserName from ListMFADevices; unfiltered expansion is invalid.",
            ),
        ),
        (
            "GetOpenIDConnectProvider",
            deferred(
                "Url, ClientIDList, ThumbprintList and Tags are safe configuration, but the output omits OpenIDConnectProviderArn. Requires identity from bound input ListOpenIDConnectProviders.Arn and parent-record merge.",
            ),
        ),
        (
            "GetOrganizationsAccessReport",
            deferred(
                "JobId is returned only by mutating GenerateOrganizationsAccessReport. No safe account enumeration discovers existing report jobs; report access history is not configurable-resource inventory.",
            ),
        ),
        (
            "GetOutboundWebIdentityFederationInfo",
            deferred(
                "IssuerIdentifier and JwtVendingEnabled are account configuration, not a guaranteed account identity; disabled accounts may omit the issuer. Requires context-account singleton identity.",
            ),
        ),
    ])
}
