use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[(
        "GetConnectionRecordingPreferences",
        "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ClientToken, ConnectionRecordingPreferences. Pinned request/ownership contract: Returns the preferences specified for recording RDP connections in the requesting Amazon Web Services account and Amazon Web Services Region.",
    )],
    denied: &[(
        DenyReason::Mutating,
        &[
            "DeleteConnectionRecordingPreferences",
            "UpdateConnectionRecordingPreferences",
        ],
    )],
};
