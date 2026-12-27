use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CreateAirflowUiUrl",
            "CreateWorkflow",
            "DeleteWorkflow",
            "StartWorkflowRun",
            "StopWorkflowRun",
            "TagResource",
            "UntagResource",
            "UpdateWorkflow",
        ],
        DenyReason::Mutating,
    ),
    Group::context(&["GetTaskInstance"], "WorkflowArn, TaskInstanceId, RunId"),
    Group::context(
        &["GetWorkflow", "ListWorkflowRuns", "ListWorkflowVersions"],
        "WorkflowArn",
    ),
    Group::context(
        &["GetWorkflowRun", "ListTaskInstances"],
        "WorkflowArn, RunId",
    ),
    Group::context(&["ListTagsForResource"], "ResourceArn"),
];

const RESOURCES: &[Resource] = &[Resource::regional_inventory(
    "ListWorkflows",
    "Workflows",
    Id::Arn("WorkflowArn"),
    Some(("NextToken", "NextToken")),
    &["WorkflowArn", "Name", "WorkflowStatus"],
    None,
)];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("mwaa-serverless", GROUPS, RESOURCES)
}
