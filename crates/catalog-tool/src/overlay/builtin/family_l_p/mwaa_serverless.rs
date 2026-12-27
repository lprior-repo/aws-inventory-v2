use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CreateAirflowUiUrl, CreateWorkflow, DeleteWorkflow, StartWorkflowRun, StopWorkflowRun,
        TagResource, UntagResource, UpdateWorkflow,
    ],
    context("WorkflowArn, TaskInstanceId, RunId") => [GetTaskInstance],
    context("WorkflowArn") => [GetWorkflow, ListWorkflowRuns, ListWorkflowVersions],
    context("WorkflowArn, RunId") => [GetWorkflowRun, ListTaskInstances],
    context("ResourceArn") => [ListTagsForResource],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListWorkflows", "Workflows", Id::Arn("WorkflowArn"), Next,
    &["WorkflowArn", "Name", "WorkflowStatus"]),
];

define_overlay!("mwaa-serverless", GROUPS, RESOURCES);
