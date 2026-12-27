use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CreateAct, CreateSession, CreateWorkflowDefinition, CreateWorkflowRun,
        DeleteWorkflowDefinition, DeleteWorkflowRun, InvokeActStep, UpdateAct, UpdateWorkflowRun,
    ],
    context("workflowDefinitionName") => [GetWorkflowDefinition, ListActs, ListWorkflowRuns],
    context("workflowDefinitionName, workflowRunId") => [GetWorkflowRun, ListSessions],
    context("clientCompatibilityVersion") => [ListModels],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListWorkflowDefinitions", "workflowDefinitionSummaries", Id::Arn("workflowDefinitionArn"), LowerNext,
    &["workflowDefinitionArn", "workflowDefinitionName", "status"]),
];

define_overlay!("nova-act", GROUPS, RESOURCES);
