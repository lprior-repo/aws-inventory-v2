use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetEnrollmentConfiguration",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is status, statusReason, organizationRuleMode, lastUpdatedTimestamp; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Retrieves the current enrollment configuration for Compute Optimizer Automation.",
            ),
        ),
        (
            "ListAccounts",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is accounts; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists the accounts in your organization that are enrolled in Compute Optimizer and whether they have enabled Automation. Only the management account or a delegated administrator can perform this action.",
            ),
        ),
        (
            "ListAutomationEventSummaries",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is automationEventSummaries; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Provides a summary of automation events based on specified filters. Only events created within the past year will be included in the summary.",
            ),
        ),
        (
            "ListAutomationEvents",
            OperationOverlay {
                queryable: vec![path("eventId")?],
                ..read(
                    "automationEvents",
                    Identity::Key(vec![path("eventId")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListAutomationRules",
            OperationOverlay {
                queryable: vec![path("ruleArn")?],
                ..read(
                    "automationRules",
                    Identity::Arn(path("ruleArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListRecommendedActionSummaries",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is recommendedActionSummaries; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Provides a summary of recommended actions based on specified filters. Management accounts and delegated administrators can retrieve recommended actions that include associated member accounts. You can associate a member account…",
            ),
        ),
        (
            "ListRecommendedActions",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is recommendedActions; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists the recommended actions based that match specified filters. Management accounts and delegated administrators can retrieve recommended actions that include associated member accounts. You can associate a member account using…",
            ),
        ),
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
