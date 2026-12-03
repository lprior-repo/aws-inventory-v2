use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "AssociateCrossAccountReplica",
                "CancelRotateSecret",
                "CreateSecret",
                "DeleteResourcePolicy",
                "DeleteSecret",
                "DisassociateCrossAccountReplica",
                "PutResourcePolicy",
                "PutSecretValue",
                "RemoveRegionsFromReplication",
                "RestoreSecret",
                "RotateSecret",
                "StopReplicationToReplica",
                "TagResource",
                "UntagResource",
                "UpdateSecret",
                "UpdateSecretVersionStage",
            ],
        ),
        (
            DenyReason::Secret,
            &["BatchGetSecretValue", "GetSecretValue"],
        ),
        (DenyReason::Content, &["GetRandomPassword"]),
    ],
};
