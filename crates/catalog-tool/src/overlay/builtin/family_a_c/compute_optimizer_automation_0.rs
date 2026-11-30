use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "AssociateAccounts",
            deferred_missing_binding(
                &["accountIds"],
                "Associates one or more member accounts with your organization's management account, enabling centralized implementation of optimization actions across those accounts. Once associated, the management account (or a delegated…",
            ),
        ),
        (
            "CreateAutomationRule",
            deferred_missing_binding(
                &[
                    "name",
                    "ruleType",
                    "recommendedActionTypes",
                    "schedule",
                    "status",
                ],
                "Creates a new automation rule to apply recommended actions to resources based on specified criteria.",
            ),
        ),
        (
            "DeleteAutomationRule",
            deferred_missing_binding(
                &["ruleArn", "ruleRevision"],
                "Deletes an existing automation rule.",
            ),
        ),
        (
            "DisassociateAccounts",
            deferred_missing_binding(
                &["accountIds"],
                "Disassociates member accounts from your organization's management account, removing centralized automation capabilities. Once disassociated, organization rules no longer apply to the member account, and the management account (or…",
            ),
        ),
        (
            "GetAutomationEvent",
            deferred_missing_binding(
                &["eventId"],
                "Retrieves details about a specific automation event.",
            ),
        ),
        (
            "GetAutomationRule",
            deferred_missing_binding(
                &["ruleArn"],
                "Retrieves details about a specific automation rule.",
            ),
        ),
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
        (
            "ListAutomationEventSteps",
            deferred_missing_binding(
                &["eventId"],
                "Lists the steps for a specific automation event. You can only list steps for events created within the past year.",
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
            "ListAutomationRulePreview",
            deferred_missing_binding(
                &["ruleType", "recommendedActionTypes"],
                "Returns a preview of the recommended actions that match your Automation rule's configuration and criteria.",
            ),
        ),
        (
            "ListAutomationRulePreviewSummaries",
            deferred_missing_binding(
                &["ruleType", "recommendedActionTypes"],
                "Returns a summary of the recommended actions that match your rule preview configuration and criteria.",
            ),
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
            "ListTagsForResource",
            deferred_missing_binding(&["resourceArn"], "Lists the tags for a specified resource."),
        ),
        (
            "RollbackAutomationEvent",
            deferred_missing_binding(
                &["eventId"],
                "Initiates a rollback for a completed automation event. Management accounts and delegated administrators can only initiate a rollback for events belonging to associated member accounts. You can associate a member account using…",
            ),
        ),
        (
            "StartAutomationEvent",
            deferred_missing_binding(
                &["recommendedActionId"],
                "Initiates a one-time, on-demand automation for the specified recommended action. Management accounts and delegated administrators can only initiate recommended actions for associated member accounts. You can associate a member…",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["resourceArn", "ruleRevision", "tags"],
                "Adds tags to the specified resource.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["resourceArn", "ruleRevision", "tagKeys"],
                "Removes tags from the specified resource.",
            ),
        ),
        (
            "UpdateAutomationRule",
            deferred_missing_binding(
                &["ruleArn", "ruleRevision"],
                "Updates an existing automation rule.",
            ),
        ),
        (
            "UpdateEnrollmentConfiguration",
            deferred_missing_binding(
                &["status"],
                "Updates your account’s Compute Optimizer Automation enrollment configuration.",
            ),
        ),
    ])
}
