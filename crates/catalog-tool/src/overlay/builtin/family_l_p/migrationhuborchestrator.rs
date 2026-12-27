use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CreateTemplate, CreateWorkflow, CreateWorkflowStep, CreateWorkflowStepGroup, DeleteTemplate,
        DeleteWorkflow, DeleteWorkflowStep, DeleteWorkflowStepGroup, RetryWorkflowStep,
        StartWorkflow, StopWorkflow, TagResource, UntagResource, UpdateTemplate, UpdateWorkflow,
        UpdateWorkflowStep, UpdateWorkflowStepGroup,
    ],
    context("id") => [GetTemplate, GetWorkflow],
    context("id, templateId, stepGroupId") => [GetTemplateStep],
    context("templateId, id") => [GetTemplateStepGroup],
    context("workflowId, stepGroupId, id") => [GetWorkflowStep],
    context("id, workflowId") => [GetWorkflowStepGroup],
    summary => [ListPlugins, ListTemplates],
    context("resourceArn") => [ListTagsForResource],
    context("templateId") => [ListTemplateStepGroups],
    context("templateId, stepGroupId") => [ListTemplateSteps],
    context("workflowId") => [ListWorkflowStepGroups],
    context("workflowId, stepGroupId") => [ListWorkflowSteps],
};

const RESOURCES: &[Resource] = &[
    inventory!(HomeRegion "ListWorkflows", "migrationWorkflowSummary", Id::Key(&["id"]), LowerNext,
    &["id", "name", "templateId", "adsApplicationConfigurationName", "status"]),
];

define_overlay!("migrationhuborchestrator", GROUPS, RESOURCES);
