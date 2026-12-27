use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "migrationhuborchestrator", &[
    inventory!(HomeRegion "ListWorkflows", "migrationWorkflowSummary", Id::Key(&["id"]), LowerNext,
    &["id", "name", "templateId", "adsApplicationConfigurationName", "status"]),
];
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
}
