use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[],
    denied: &[
        (
            DenyReason::Content,
            &[
                "CountClosedWorkflowExecutions",
                "CountOpenWorkflowExecutions",
                "CountPendingActivityTasks",
                "CountPendingDecisionTasks",
                "DeprecateActivityType",
                "DeprecateDomain",
                "DeprecateWorkflowType",
                "DescribeActivityType",
                "DescribeDomain",
                "DescribeWorkflowExecution",
                "DescribeWorkflowType",
                "GetWorkflowExecutionHistory",
                "ListClosedWorkflowExecutions",
                "ListOpenWorkflowExecutions",
                "ListTagsForResource",
                "PollForActivityTask",
                "PollForDecisionTask",
                "RecordActivityTaskHeartbeat",
                "RespondActivityTaskCanceled",
                "RespondActivityTaskCompleted",
                "RespondActivityTaskFailed",
                "RespondDecisionTaskCompleted",
                "SignalWorkflowExecution",
                "UndeprecateActivityType",
                "UndeprecateDomain",
                "UndeprecateWorkflowType",
            ],
        ),
        (
            DenyReason::Mutating,
            &[
                "DeleteActivityType",
                "DeleteWorkflowType",
                "RegisterActivityType",
                "RegisterDomain",
                "RegisterWorkflowType",
                "RequestCancelWorkflowExecution",
                "StartWorkflowExecution",
                "TagResource",
                "TerminateWorkflowExecution",
                "UntagResource",
            ],
        ),
    ],
};
