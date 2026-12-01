use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[],
    denied: &[(
        DenyReason::Mutating,
        &[
            "CreateAccessPoint",
            "CreateFileSystem",
            "CreateMountTarget",
            "CreateMountSession",
            "DeleteAccessPoint",
            "DeleteFileSystem",
            "DeleteFileSystemPolicy",
            "DeleteMountTarget",
            "PutFileSystemPolicy",
            "PutSynchronizationConfiguration",
            "TagResource",
            "UntagResource",
            "UpdateMountTarget",
        ],
    )],
};
