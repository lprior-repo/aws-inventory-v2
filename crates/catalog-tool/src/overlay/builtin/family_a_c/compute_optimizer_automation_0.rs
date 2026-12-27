use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        key_listing(
            "ListAutomationEvents",
            "automationEvents",
            "eventId",
            "nextToken",
        )?,
        arn_listing(
            "ListAutomationRules",
            "automationRules",
            "ruleArn",
            "nextToken",
        )?,
        (
            "ListOrganizationEnrollmentConfigurations",
            deferred(
                "Deferred: this organization-wide list is restricted to the management account or a delegated administrator and returns enrollment configuration applied at organization, OU, and account scopes; no delegated-administrator context or complete organization resource boundary is represented by the regional inventory plan.",
            ),
        ),
        (
            "ListOrganizationalUnits",
            deferred(
                "Deferred: this organization-wide list is restricted to the management account or a delegated administrator and traverses the organization root and OUs; no delegated-administrator context or complete organization resource boundary is represented by the regional inventory plan.",
            ),
        ),
    ])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AssociateAccounts",
    "CreateAutomationRule",
    "DeleteAutomationRule",
    "DisassociateAccounts",
    "GetAutomationEvent",
    "GetAutomationRule",
    "ListAutomationEventSteps",
    "ListAutomationRulePreview",
    "ListAutomationRulePreviewSummaries",
    "ListTagsForResource",
    "RollbackAutomationEvent",
    "StartAutomationEvent",
    "TagResource",
    "UntagResource",
    "UpdateAutomationRule",
    "UpdateEnrollmentConfiguration",
];

reviewed_deferrals! {
    "GetEnrollmentConfiguration" => Output("status, statusReason, organizationRuleMode, lastUpdatedTimestamp", "Retrieves the current enrollment configuration for Compute Optimizer Automation."),
    "ListAccounts" => Output("accounts", "Lists the accounts in your organization that are enrolled in Compute Optimizer and whether they have enabled Automation. Only the management account or a delegated administrator can perform this action."),
    "ListAutomationEventSummaries" => Output("automationEventSummaries", "Provides a summary of automation events based on specified filters. Only events created within the past year will be included in the summary."),
    "ListRecommendedActionSummaries" => Output("recommendedActionSummaries", "Provides a summary of recommended actions based on specified filters. Management accounts and delegated administrators can retrieve recommended actions that include associated member accounts. You can associate a member account…"),
    "ListRecommendedActions" => Output("recommendedActions", "Lists the recommended actions based that match specified filters. Management accounts and delegated administrators can retrieve recommended actions that include associated member accounts. You can associate a member account using…"),
}
