use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "mwaa-serverless", &[
    inventory!(Region "ListWorkflows", "Workflows", Id::Arn("WorkflowArn"), Next,
    &["WorkflowArn", "Name", "WorkflowStatus"]),
];
    deny(DenyReason::Mutating) => [
        CreateAirflowUiUrl, CreateWorkflow, DeleteWorkflow, StartWorkflowRun, StopWorkflowRun,
        TagResource, UntagResource, UpdateWorkflow,
    ],
    context("WorkflowArn, TaskInstanceId, RunId") => [GetTaskInstance],
    context("WorkflowArn") => [GetWorkflow, ListWorkflowRuns, ListWorkflowVersions],
    context("WorkflowArn, RunId") => [GetWorkflowRun, ListTaskInstances],
    context("ResourceArn") => [ListTagsForResource],
}
