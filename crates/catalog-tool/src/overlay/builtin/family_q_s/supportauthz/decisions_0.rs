use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "CreateSupportPermit",
                "DeleteSupportPermit",
                "RejectSupportPermitRequest",
                "TagResource",
                "UntagResource",
            ],
        ),
        (
            DenyReason::Secret,
            &["ListSupportPermitRequests", "ListSupportPermits"],
        ),
    ],
};
