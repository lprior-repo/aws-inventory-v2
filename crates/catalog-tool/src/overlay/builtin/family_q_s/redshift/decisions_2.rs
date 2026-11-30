use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "RegisterNamespace",
                "RejectDataShare",
                "ResetClusterParameterGroup",
                "RestoreTableFromClusterSnapshot",
                "RevokeClusterSecurityGroupIngress",
                "RevokeEndpointAccess",
                "RevokeSnapshotAccess",
                "UpdatePartnerStatus",
            ],
        ),
        (
            DenyReason::Secret,
            &[
                "ResizeCluster",
                "RestoreFromClusterSnapshot",
                "ResumeCluster",
                "RotateEncryptionKey",
            ],
        ),
    ],
};
