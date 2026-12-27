use super::lowering::{arn, from_binding, keys, operations, plan};
use super::{name, path};
use crate::overlay::{
    FixedValue, Identity, IdentityField, NameError, Paginator, ResourceProjection, Scope,
    TagEndpoint, TagEndpointParent, TagEndpointRequest, TagEndpointSelector, TokenPair,
};

super::lowering::reviewed_service! {
    "iam", "2026-11-15", "Automated Sol model review; no human approval";
    plans operations! {
        "GetInstanceProfile" => plan!(Expand Account "InstanceProfile", arn("Arn")?, Paginator::None,
            exclude_response_members: vec![path(
                    "InstanceProfile.Roles.AssumeRolePolicyDocument",
                )?],
            tags: Some(path("Tags")?),
            bind: from_binding("InstanceProfileName", "ListInstanceProfiles", "InstanceProfileName")?),
        "GetLoginProfile" => plan!(Expand Account "$", keys(&["LoginProfile.UserName"])?, Paginator::None,
            bind: from_binding("UserName", "ListUsers", "UserName")?),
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
            Expand Account "AccessKeyMetadata", keys(&["AccessKeyId"])?, marker_paginator()?,
            page_size: Some(1000),
            bind: from_binding("UserName", "ListUsers", "UserName")?),
        "ListAccountAliases" => plan!(
            Enumerate Account "AccountAliases", keys(&["$"])?, marker_paginator()?),
        "ListGroupPolicies" => plan!(Expand Account "PolicyNames", Identity::CorrelatedKey(vec![
                    IdentityField::Request(path("GroupName")?),
                    IdentityField::Selected(path("$")?),
                ]), marker_paginator()?,
            bind: from_binding("GroupName", "ListGroups", "GroupName")?),
        "ListGroups" => plan!(Enumerate Account "Groups", arn("Arn")?, marker_paginator()?,
            page_size: Some(1000)),
        "ListInstanceProfiles" => plan!(
            Enumerate Account "InstanceProfiles", arn("Arn")?, marker_paginator()?,
            exclude_response_members: vec![path(
                    "InstanceProfiles.Roles.AssumeRolePolicyDocument",
                )?],
            page_size: Some(1000)),
        "ListInstanceProfilesForRole" => plan!(Expand Account "InstanceProfiles", arn("Arn")?, marker_paginator()?,
            exclude_response_members: vec![path(
                    "InstanceProfiles.Roles.AssumeRolePolicyDocument",
                )?],
            bind: from_binding("RoleName", "ListRoles", "RoleName")?,
            page_size: Some(1000)),
        "ListMFADevices" => plan!(
            Expand Account "MFADevices", keys(&["SerialNumber"])?, marker_paginator()?,
            page_size: Some(1000),
            bind: from_binding("UserName", "ListUsers", "UserName")?),
        "ListOpenIDConnectProviders" => plan!(Enumerate Account "OpenIDConnectProviderList", arn("Arn")?, Paginator::None),
        "ListPolicies" => plan!(Enumerate Account "Policies", arn("Arn")?, marker_paginator()?,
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
                ]), marker_paginator()?,
            bind: from_binding("PolicyArn", "ListPolicies", "Arn")?,
            queryable: vec![path("VersionId")?]),
        "ListRolePolicies" => plan!(Expand Account "PolicyNames", Identity::CorrelatedKey(vec![
                    IdentityField::Request(path("RoleName")?),
                    IdentityField::Selected(path("$")?),
                ]), marker_paginator()?,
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
            .operation(Scope::Account, marker_paginator()?)?,
        "ListRoles" => plan!(Enumerate Account "Roles", arn("Arn")?, marker_paginator()?,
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
        "ListSSHPublicKeys" => plan!(
            Expand Account "SSHPublicKeys", keys(&["UserName", "SSHPublicKeyId"])?, marker_paginator()?,
            page_size: Some(1000),
            bind: from_binding("UserName", "ListUsers", "UserName")?),
        "ListServerCertificates" => plan!(
            Enumerate Account "ServerCertificateMetadataList", arn("Arn")?, marker_paginator()?,
            page_size: Some(1000)),
        "ListServiceSpecificCredentials" => plan!(
            Enumerate Account "ServiceSpecificCredentials", keys(&["UserName", "ServiceSpecificCredentialId"])?, marker_paginator()?,
            fixed: [(path("AllUsers")?, FixedValue::Boolean(true))]
                    .into_iter()
                    .collect(),
            queryable: vec![path("UserName")?, path("ServiceSpecificCredentialId")?]),
        "ListUserPolicies" => plan!(Expand Account "PolicyNames", Identity::CorrelatedKey(vec![
                    IdentityField::Request(path("UserName")?),
                    IdentityField::Selected(path("$")?),
                ]), marker_paginator()?,
            bind: from_binding("UserName", "ListUsers", "UserName")?),
        "ListUsers" => plan!(Enumerate Account "Users", arn("Arn")?, marker_paginator()?,
            page_size: Some(1000),
            exclude_from_hash: vec![path("PasswordLastUsed")?]),
        "ListVirtualMFADevices" => plan!(
            Enumerate Account "VirtualMFADevices", keys(&["SerialNumber"])?, marker_paginator()?,
            exclude_response_members: vec![
                path("VirtualMFADevices.Base32StringSeed")?,
                path("VirtualMFADevices.QRCodePNG")?,
            ],
            page_size: Some(1000)),
    }?;
    deny {
        Content => [
            GetCredentialReport, GetHumanReadableSummary, GetSSHPublicKey, GetServerCertificate,
            ListSigningCertificates,
        ],
        Mutating => [
            AcceptDelegationRequest, AcquireRole, AddClientIDToOpenIDConnectProvider,
            AddRoleToInstanceProfile, AddUserToGroup, AssociateDelegationRequest, AttachGroupPolicy,
            AttachRolePolicy, AttachUserPolicy, ChangePassword, CreateAccessKey, CreateAccountAlias,
            CreateDelegationRequest, CreateGroup, CreateInstanceProfile, CreateLoginProfile,
            CreateOpenIDConnectProvider, CreatePolicy, CreatePolicyVersion, CreateRole,
            CreateSAMLProvider, CreateServiceLinkedRole, CreateServiceSpecificCredential,
            CreateUser, CreateVirtualMFADevice, DeactivateMFADevice, DeleteAccessKey,
            DeleteAccountAlias, DeleteAccountPasswordPolicy, DeleteGroup, DeleteGroupPolicy,
            DeleteInstanceProfile, DeleteLoginProfile, DeleteOpenIDConnectProvider, DeletePolicy,
            DeletePolicyVersion, DeleteRole, DeleteRolePermissionsBoundary, DeleteRolePolicy,
            DeleteSAMLProvider, DeleteSSHPublicKey, DeleteServerCertificate,
            DeleteServiceLinkedRole, DeleteServiceSpecificCredential, DeleteSigningCertificate,
            DeleteUser, DeleteUserPermissionsBoundary, DeleteUserPolicy, DeleteVirtualMFADevice,
            DetachGroupPolicy, DetachRolePolicy, DetachUserPolicy,
            DisableOrganizationsRootCredentialsManagement, DisableOrganizationsRootSessions,
            DisableOutboundWebIdentityFederation, EnableMFADevice,
            EnableOrganizationsRootCredentialsManagement, EnableOrganizationsRootSessions,
            EnableOutboundWebIdentityFederation, GenerateCredentialReport,
            GenerateOrganizationsAccessReport, GenerateServiceLastAccessedDetails,
            PutAccountProperties, PutGroupPolicy, PutRolePermissionsBoundary, PutRolePolicy,
            PutUserPermissionsBoundary, PutUserPolicy, RejectDelegationRequest,
            RemoveClientIDFromOpenIDConnectProvider, RemoveRoleFromInstanceProfile,
            RemoveUserFromGroup, ResetServiceSpecificCredential, ResyncMFADevice,
            SendDelegationToken, SetDefaultPolicyVersion, SetSecurityTokenServicePreferences,
            TagInstanceProfile, TagMFADevice, TagOpenIDConnectProvider, TagPolicy, TagRole,
            TagSAMLProvider, TagServerCertificate, TagUser, UntagInstanceProfile, UntagMFADevice,
            UntagOpenIDConnectProvider, UntagPolicy, UntagRole, UntagSAMLProvider,
            UntagServerCertificate, UntagUser, UpdateAccessKey, UpdateAccountPasswordPolicy,
            UpdateAssumeRolePolicy, UpdateDelegationRequest, UpdateGroup, UpdateLoginProfile,
            UpdateOpenIDConnectProviderThumbprint, UpdateRole, UpdateRoleDescription,
            UpdateSAMLProvider, UpdateSSHPublicKey, UpdateServerCertificate,
            UpdateServiceSpecificCredential, UpdateSigningCertificate, UpdateUser,
            UploadSSHPublicKey, UploadServerCertificate, UploadSigningCertificate,
        ],
        ReferenceData => [
            GetContextKeysForCustomPolicy, SimulateCustomPolicy, SimulatePrincipalPolicy,
        ],
    }
    defer {
        "GetAccessKeyLastUsed" => "The output omits the required AccessKeyId identity. Bind AccessKeyId from ListAccessKeys.AccessKeyId after shared input-context identity and parent metadata merge are available; exclude AccessKeyLastUsed.LastUsedDate from configuration hashing.",
        "GetAccountAuthorizationDetails" => "UserDetailList, GroupDetailList, RoleDetailList and Policies require multiple typed item selections and relationship extraction; embedded URL-encoded inline, managed and trust policies require bounded model-driven decoding and sanitization before adapter-equivalent publication.",
        "GetAccountPasswordPolicy" => "PasswordPolicy contains safe account configuration but no account identifier. Requires context-account singleton identity and account-record enrichment, neither expressible by output-only identity paths.",
        "GetAccountProperties" => "Properties is a map of Namespace/PropertyName to values, with no account identifier. Requires context-account singleton identity and preservation of map keys for typed account configuration.",
        "GetAccountSummary" => "SummaryMap contains mutable usage counts and quotas, not an output account identifier. Requires context-account identity and per-counter hash exclusions before account metadata enrichment.",
        "GetContextKeysForPrincipalPolicy" => "PolicySourceArn must fan in user, group and role ARN sources; ContextKeyNames is a scalar list requiring principal-qualified scalar identity. One-source bindings and output-only identity cannot encode that analysis result.",
        "GetDelegationRequest" => "DelegationRequest includes RequestMessage, Notes and RejectionReason user-authored message content; no response projection exists to persist only delegation configuration metadata.",
        "GetGroup" => "Group is sibling metadata and Users is a paginated member list. Requires group-user membership edges and preservation of the input/group identity on each selected user; selecting Users alone loses the membership relationship.",
        "GetGroupPolicy" => "GroupName and PolicyName identify the inline configuration, but PolicyDocument is URL-encoded policy text. Requires bounded policy decoding and reviewed relation extraction rather than retaining opaque runtime JSON policy strings.",
        "GetMFADevice" => "GetMFADevice accepts only FIDO security-key ARNs, while ListMFADevices.SerialNumber also includes virtual-device ARNs and hardware serial numbers. Requires a generic device-kind eligibility predicate before binding SerialNumber and UserName from ListMFADevices; unfiltered expansion is invalid.",
        "GetOpenIDConnectProvider" => "Url, ClientIDList, ThumbprintList and Tags are safe configuration, but the output omits OpenIDConnectProviderArn. Requires identity from bound input ListOpenIDConnectProviders.Arn and parent-record merge.",
        "GetOrganizationsAccessReport" => "JobId is returned only by mutating GenerateOrganizationsAccessReport. No safe account enumeration discovers existing report jobs; report access history is not configurable-resource inventory.",
        "GetOutboundWebIdentityFederationInfo" => "IssuerIdentifier and JwtVendingEnabled are account configuration, not a guaranteed account identity; disabled accounts may omit the issuer. Requires context-account singleton identity.",
        "GetPolicyVersion" => "PolicyVersion.VersionId is only policy-local and the output omits PolicyArn. Requires correlated parent PolicyArn plus Versions.VersionId lineage, parent-qualified identity and bounded decoding of URL-encoded PolicyVersion.Document.",
        "GetRolePolicy" => "RoleName and PolicyName identify inline configuration, but PolicyDocument is URL-encoded policy text. Requires bounded policy decoding and reviewed relation extraction rather than retaining opaque runtime JSON policy strings.",
        "GetRoleTemplateVersion" => "TemplateArn can occur at Roles.SourceRoleTemplate.TemplateArn. RoleTemplateVersion embeds trust/inline policy templates; no approved omission or content-read capability exists.",
        "GetSAMLProvider" => "Output omits SAMLProviderArn; requires parent input identity from ListSAMLProviders.Arn. SAMLMetadataDocument is uploaded XML configuration requiring reviewed bounded handling; PrivateKeyList contains KeyId and Timestamp metadata only, not private key bytes.",
        "GetServiceLastAccessedDetails" => "Required JobId comes only from mutating GenerateServiceLastAccessedDetails, with report ownership tied to its generating session. No read-only resource enumeration discovers these asynchronous access-history jobs.",
        "GetServiceLastAccessedDetailsWithEntities" => "Required JobId comes only from mutating GenerateServiceLastAccessedDetails and ServiceNamespace from that report. Requires session-correlated report job lineage; historical entity access is not configurable-resource enumeration.",
        "GetServiceLinkedRoleDeletionStatus" => "DeletionTaskId comes only from mutating DeleteServiceLinkedRole. No read-only operation enumerates deletion tasks, so inventory cannot bind this deletion workflow input.",
        "GetUserPolicy" => "UserName and PolicyName identify inline configuration, but PolicyDocument is URL-encoded policy text. Requires bounded policy decoding and reviewed relation extraction rather than retaining opaque runtime JSON policy strings.",
        "ListAttachedGroupPolicies" => "AttachedPolicies contains PolicyArn and PolicyName but omits GroupName. Requires parent group-to-policy attachment edges and parent-context retention; independent policy records lose the attachment semantics.",
        "ListAttachedRolePolicies" => "AttachedPolicies contains PolicyArn and PolicyName but omits RoleName. Requires parent role-to-policy attachment edge extraction; independent policy records lose the attachment semantics.",
        "ListAttachedUserPolicies" => "AttachedPolicies contains PolicyArn and PolicyName but omits UserName. Requires parent user-to-policy attachment edges and parent-context retention; independent policy records lose the attachment semantics.",
        "ListDelegationRequests" => "DelegationRequests uses full DelegationRequest values including RequestMessage, Notes and RejectionReason. Requires metadata-only response projection; overlay-only Marker pagination also needs compiler support and must honor lowercase isTruncated.",
        "ListEntitiesForPolicy" => "PolicyGroups, PolicyUsers and PolicyRoles need three typed output selections and attachment-versus-permissions-boundary relationship semantics. Each child requires retained input PolicyArn; one item selector cannot represent this graph.",
        "ListGroupsForUser" => "Groups has valid group ARNs but omits the requested UserName. Requires membership edge extraction with input user context; independently storing groups discards the operation purpose.",
        "ListInstanceProfileTags" => "Tags contains only Key and Value. Requires owner identity from ListInstanceProfiles.InstanceProfileName and paginated tag merge into the instance-profile record, not globally keyed tag resources.",
        "ListMFADeviceTags" => "Tags contains only Key and Value. Requires owner identity from ListMFADevices.SerialNumber and paginated parent-tag merge; the API applies to virtual devices, requiring device-kind discrimination before scheduling.",
        "ListOpenIDConnectProviderTags" => "Tags contains only Key and Value. Requires input owner ARN from ListOpenIDConnectProviders.Arn and paginated parent-tag merge rather than tag resources with colliding Key identities.",
        "ListOrganizationsFeatures" => "EnabledFeatures is organization configuration and OrganizationId identifies the organization, but organization-scoped metadata merge is absent. Must preserve the organization/account relationship rather than create an unrelated feature resource.",
        "ListPoliciesGrantingServiceAccess" => "Arn requires fan-in from users, groups and roles; required ServiceNamespaces has no read-only complete namespace discovery for this analysis. Nested PoliciesGrantingServiceAccess requires principal/service-qualified relationships and mixed inline/managed policy identities.",
        "ListPolicyTags" => "Tags contains only Key and Value. Requires owner ARN from ListPolicies.Arn and paginated tag merge into the local managed-policy record.",
        "ListSAMLProviderTags" => "Tags contains only Key and Value. Requires owner ARN from ListSAMLProviders.Arn and paginated parent-tag merge.",
        "ListServerCertificateTags" => "Tags contains only Key and Value. Requires owner identity from ListServerCertificates.ServerCertificateName and paginated tag merge into the certificate metadata record.",
        "ListUserTags" => "Tags contains only Key and Value. Requires owner identity from ListUsers.UserName and paginated tag merge into that user.",
    }
}

fn marker_paginator() -> Result<Paginator, NameError> {
    let marker = path("Marker")?;
    Ok(Paginator::Tokens {
        pairs: vec![TokenPair {
            input: marker.clone(),
            output: marker,
            optional: false,
        }],
        truncated: Some(path("IsTruncated")?),
    })
}
