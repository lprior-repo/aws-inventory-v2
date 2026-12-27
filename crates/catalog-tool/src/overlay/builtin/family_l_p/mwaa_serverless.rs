use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreateAirflowUiUrl,
            CreateWorkflow,
            DeleteWorkflow,
            StartWorkflowRun,
            StopWorkflowRun,
            TagResource,
            UntagResource,
            UpdateWorkflow
        ],
        DenyReason::Mutating,
    ),
    Group::context(ops![GetTaskInstance], "WorkflowArn, TaskInstanceId, RunId"),
    Group::context(
        ops![GetWorkflow, ListWorkflowRuns, ListWorkflowVersions],
        "WorkflowArn",
    ),
    Group::context(
        ops![GetWorkflowRun, ListTaskInstances],
        "WorkflowArn, RunId",
    ),
    Group::context(ops![ListTagsForResource], "ResourceArn"),
];

const RESOURCES: &[Resource] = &[Resource::regional_inventory(
    "ListWorkflows",
    "Workflows",
    Id::Arn("WorkflowArn"),
    Some(("NextToken", "NextToken")),
    &["WorkflowArn", "Name", "WorkflowStatus"],
    None,
)];

define_overlay!("mwaa-serverless", GROUPS, RESOURCES);
