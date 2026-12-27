use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CreateAct",
            "CreateSession",
            "CreateWorkflowDefinition",
            "CreateWorkflowRun",
            "DeleteWorkflowDefinition",
            "DeleteWorkflowRun",
            "InvokeActStep",
            "UpdateAct",
            "UpdateWorkflowRun",
        ],
        DenyReason::Mutating,
    ),
    Group::context(
        &["GetWorkflowDefinition", "ListActs", "ListWorkflowRuns"],
        "workflowDefinitionName",
    ),
    Group::context(
        &["GetWorkflowRun", "ListSessions"],
        "workflowDefinitionName, workflowRunId",
    ),
    Group::context(&["ListModels"], "clientCompatibilityVersion"),
];

const RESOURCES: &[Resource] = &[Resource::regional_inventory(
    "ListWorkflowDefinitions",
    "workflowDefinitionSummaries",
    Id::Arn("workflowDefinitionArn"),
    Some(("nextToken", "nextToken")),
    &["workflowDefinitionArn", "workflowDefinitionName", "status"],
    None,
)];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("nova-act", GROUPS, RESOURCES)
}
