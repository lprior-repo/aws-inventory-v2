use super::super::lowering;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreatePlatformEndpoint",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "CreateSMSSandboxPhoneNumber",
            lowering::denied(DenyReason::Mutating),
        ),
        ("CreateTopic", lowering::denied(DenyReason::Mutating)),
        ("DeleteEndpoint", lowering::denied(DenyReason::Mutating)),
        (
            "DeletePlatformApplication",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "DeleteSMSSandboxPhoneNumber",
            lowering::denied(DenyReason::Mutating),
        ),
        ("DeleteTopic", lowering::denied(DenyReason::Mutating)),
        ("OptInPhoneNumber", lowering::denied(DenyReason::Mutating)),
        ("Publish", lowering::denied(DenyReason::Mutating)),
        ("PublishBatch", lowering::denied(DenyReason::Mutating)),
        (
            "PutDataProtectionPolicy",
            lowering::denied(DenyReason::Mutating),
        ),
        ("RemovePermission", lowering::denied(DenyReason::Mutating)),
        (
            "SetEndpointAttributes",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "SetPlatformApplicationAttributes",
            lowering::denied(DenyReason::Mutating),
        ),
        ("SetSMSAttributes", lowering::denied(DenyReason::Mutating)),
        (
            "SetSubscriptionAttributes",
            lowering::denied(DenyReason::Mutating),
        ),
        ("SetTopicAttributes", lowering::denied(DenyReason::Mutating)),
        ("Subscribe", lowering::denied(DenyReason::Mutating)),
        ("TagResource", lowering::denied(DenyReason::Mutating)),
        ("Unsubscribe", lowering::denied(DenyReason::Mutating)),
    ])
}
