use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[(
        "GetAccountAlias",
        "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members accountAlias. Pinned request/ownership contract: Retrieves the alias from an Amazon Web Services account ID. The alias appears in the Amazon Web Services Support App page of the Amazon Web Services Support Center. The alias also appears in Slack messages from the Amazon Web Services Support App.",
    )],
    denied: &[(
        DenyReason::Mutating,
        &[
            "CreateSlackChannelConfiguration",
            "DeleteAccountAlias",
            "DeleteSlackChannelConfiguration",
            "DeleteSlackWorkspaceConfiguration",
            "PutAccountAlias",
            "RegisterSlackWorkspaceForOrganization",
            "UpdateSlackChannelConfiguration",
        ],
    )],
};
