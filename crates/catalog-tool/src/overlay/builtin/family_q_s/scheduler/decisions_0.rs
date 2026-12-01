use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetSchedule",
            "Required selectors Name are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Arn, GroupName, Name, ScheduleExpression, StartDate, EndDate, Description, ScheduleExpressionTimezone, State, CreationDate, LastModificationDate, KmsKeyArn, Target, FlexibleTimeWindow, ActionAfterCompletion. Pinned purpose: Retrieves the specified schedule.",
        ),
        (
            "GetScheduleGroup",
            "Required selectors Name are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Arn, Name, State, CreationDate, LastModificationDate. Pinned purpose: Retrieves the specified schedule group.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Lists the tags associated with the Scheduler resource.",
        ),
    ],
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
