use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[(
        "ListTagsForResource",
        "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Lists the tags associated with the Scheduler resource.",
    )],
    denied: &[(
        DenyReason::Mutating,
        &[
            "CreateSchedule",
            "CreateScheduleGroup",
            "DeleteSchedule",
            "DeleteScheduleGroup",
            "TagResource",
            "UntagResource",
            "UpdateSchedule",
        ],
    )],
};
