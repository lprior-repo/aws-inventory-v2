use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreateAct,
            CreateSession,
            CreateWorkflowDefinition,
            CreateWorkflowRun,
            DeleteWorkflowDefinition,
            DeleteWorkflowRun,
            InvokeActStep,
            UpdateAct,
            UpdateWorkflowRun
        ],
        DenyReason::Mutating,
    ),
    Group::context(
        ops![GetWorkflowDefinition, ListActs, ListWorkflowRuns],
        "workflowDefinitionName",
    ),
    Group::context(
        ops![GetWorkflowRun, ListSessions],
        "workflowDefinitionName, workflowRunId",
    ),
    Group::context(ops![ListModels], "clientCompatibilityVersion"),
];

const RESOURCES: &[Resource] = &[Resource::regional_inventory(
    "ListWorkflowDefinitions",
    "workflowDefinitionSummaries",
    Id::Arn("workflowDefinitionArn"),
    Some(("nextToken", "nextToken")),
    &["workflowDefinitionArn", "workflowDefinitionName", "status"],
    None,
)];

define_overlay!("nova-act", GROUPS, RESOURCES);
