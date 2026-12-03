use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "ListAccountAssignmentsForPrincipal",
            "Required PrincipalId (with PrincipalType) has no callable in-service parent: sso-admin does not list identity-store users or groups, so the principal is not bound to owned inventory.",
        ),
        (
            "ListApplicationAssignmentsForPrincipal",
            "Required PrincipalId (with PrincipalType) has no callable in-service parent: sso-admin does not list identity-store users or groups, so the principal is not bound to owned inventory.",
        ),
        (
            "ListApplicationGrants",
            "Grants is a union of grant variants (AuthorizationCode, JwtBearer, RefreshToken, TokenExchange) with no single required identity member, so no total item identity exists.",
        ),
        (
            "ListCustomerManagedPolicyReferencesInPermissionSet",
            "CustomerManagedPolicyReference.Path is optional in the model, so the (Name, Path) identity is not guaranteed non-null or unique per item.",
        ),
        (
            "ListManagedPoliciesInPermissionSet",
            "Returns AWS-managed policy references shared across all accounts (reference data, not owned inventory).",
        ),
    ],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "AddRegion",
                "AttachCustomerManagedPolicyReferenceToPermissionSet",
                "AttachManagedPolicyToPermissionSet",
                "CreateAccountAssignment",
                "CreateApplication",
                "CreateApplicationAssignment",
                "CreateInstance",
                "CreateInstanceAccessControlAttributeConfiguration",
                "CreatePermissionSet",
                "CreateTrustedTokenIssuer",
                "DeleteAccountAssignment",
                "DeleteApplication",
                "DeleteApplicationAccessScope",
                "DeleteApplicationAssignment",
                "DeleteApplicationAuthenticationMethod",
                "DeleteApplicationGrant",
                "DeleteInlinePolicyFromPermissionSet",
                "DeleteInstance",
                "DeleteInstanceAccessControlAttributeConfiguration",
                "DeletePermissionSet",
                "DeletePermissionsBoundaryFromPermissionSet",
                "DeleteTrustedTokenIssuer",
                "DetachCustomerManagedPolicyReferenceFromPermissionSet",
                "DetachManagedPolicyFromPermissionSet",
            ],
        ),
        (DenyReason::ReferenceData, &["ListApplicationProviders"]),
    ],
};
