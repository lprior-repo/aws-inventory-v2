service_decisions! {
    defer {}
    deny {
        Content => [
            CountClosedWorkflowExecutions, CountOpenWorkflowExecutions, CountPendingActivityTasks,
            CountPendingDecisionTasks, DeprecateActivityType, DeprecateDomain,
            DeprecateWorkflowType, DescribeActivityType, DescribeDomain, DescribeWorkflowExecution,
            DescribeWorkflowType, GetWorkflowExecutionHistory, ListClosedWorkflowExecutions,
            ListOpenWorkflowExecutions, ListTagsForResource, PollForActivityTask,
            PollForDecisionTask, RecordActivityTaskHeartbeat, RespondActivityTaskCanceled,
            RespondActivityTaskCompleted, RespondActivityTaskFailed, RespondDecisionTaskCompleted,
            SignalWorkflowExecution, UndeprecateActivityType, UndeprecateDomain,
            UndeprecateWorkflowType,
        ],
        Mutating => [
            DeleteActivityType, DeleteWorkflowType, RegisterActivityType, RegisterDomain,
            RegisterWorkflowType, RequestCancelWorkflowExecution, StartWorkflowExecution,
            TagResource, TerminateWorkflowExecution, UntagResource,
        ],
    }
}
