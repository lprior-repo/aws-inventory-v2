use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetConsoleAuthorizationConfiguration",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members targetId, scope, consoleAuthorizationEnabled. Pinned request/ownership contract: Get console authorization configuration with automatic scope detection",
        ),
        (
            "GetResourcePolicy",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members signinResourceBasedPolicy. Pinned request/ownership contract: Retrieve the account's consolidated SignIn resource-based policy",
        ),
        (
            "ListResourcePermissionStatements",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members permissionStatements, nextToken. Pinned request/ownership contract: Retrieve all permission statements in the account's SignIn resource-based policy",
        ),
        (
            "GetSession",
            "Requires a session identifier and returns session state without a reviewed account-owned resource identity binding.",
        ),
        (
            "ListSessions",
            "Returns session history without a reviewed account-owned resource identity contract; no inventory policy is approved.",
        ),
    ],
    denied: &[
        (
            DenyReason::Secret,
            &[
                "CreateBearerToken",
                "CreateOAuth2Token",
                "CreateOAuth2TokenWithIAM",
                "CreateOAuth2TokenWithTokenExchange",
                "IntrospectOAuth2TokenWithIAM",
                "RevokeOAuth2TokenWithIAM",
            ],
        ),
        (
            DenyReason::Mutating,
            &[
                "DeleteConsoleAuthorizationConfiguration",
                "DeleteResourcePermissionStatement",
                "PutConsoleAuthorizationConfiguration",
                "PutResourcePermissionStatement",
                "BatchRevokeSessions",
            ],
        ),
    ],
};
