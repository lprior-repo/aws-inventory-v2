use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "nova-act", &[
    inventory!(Region "ListWorkflowDefinitions", "workflowDefinitionSummaries", Id::Arn("workflowDefinitionArn"), LowerNext,
    &["workflowDefinitionArn", "workflowDefinitionName", "status"]),
];
    deny(DenyReason::Mutating) => [
        CreateAct, CreateSession, CreateWorkflowDefinition, CreateWorkflowRun,
        DeleteWorkflowDefinition, DeleteWorkflowRun, InvokeActStep, UpdateAct, UpdateWorkflowRun,
    ],
    context("workflowDefinitionName") => [GetWorkflowDefinition, ListActs, ListWorkflowRuns],
    context("workflowDefinitionName, workflowRunId") => [GetWorkflowRun, ListSessions],
    context("clientCompatibilityVersion") => [ListModels],
}
