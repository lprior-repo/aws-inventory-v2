use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateBudget",
            deferred_missing_binding(
                &["AccountId", "Budget"],
                "Creates a budget and, if included, notifications and subscribers. Only one of BudgetLimit or PlannedBudgetLimits can be present in the syntax at one time. Use the syntax that matches your use case. The Request Syntax section…",
            ),
        ),
        (
            "CreateBudgetAction",
            deferred_missing_binding(
                &[
                    "AccountId",
                    "BudgetName",
                    "NotificationType",
                    "ActionType",
                    "ActionThreshold",
                    "Definition",
                    "ExecutionRoleArn",
                    "ApprovalModel",
                    "Subscribers",
                ],
                "Creates a budget action.",
            ),
        ),
        (
            "CreateNotification",
            deferred_missing_binding(
                &["AccountId", "BudgetName", "Notification", "Subscribers"],
                "Creates a notification. You must create the budget before you create the associated notification.",
            ),
        ),
        (
            "CreateSubscriber",
            deferred_missing_binding(
                &["AccountId", "BudgetName", "Notification", "Subscriber"],
                "Creates a subscriber. You must create the associated budget and notification before you create the subscriber.",
            ),
        ),
        (
            "DeleteBudget",
            deferred_missing_binding(
                &["AccountId", "BudgetName"],
                "Deletes a budget. You can delete your budget at any time. Deleting a budget also deletes the notifications and subscribers that are associated with that budget.",
            ),
        ),
        (
            "DeleteBudgetAction",
            deferred_missing_binding(
                &["AccountId", "BudgetName", "ActionId"],
                "Deletes a budget action.",
            ),
        ),
        (
            "DeleteNotification",
            deferred_missing_binding(
                &["AccountId", "BudgetName", "Notification"],
                "Deletes a notification. Deleting a notification also deletes the subscribers that are associated with the notification.",
            ),
        ),
        (
            "DeleteSubscriber",
            deferred_missing_binding(
                &["AccountId", "BudgetName", "Notification", "Subscriber"],
                "Deletes a subscriber. Deleting the last subscriber to a notification also deletes the notification.",
            ),
        ),
        (
            "DescribeBudget",
            deferred_missing_binding(
                &["AccountId", "BudgetName"],
                "Describes a budget. The Request Syntax section shows the BudgetLimit syntax. For PlannedBudgetLimits , see the Examples section.",
            ),
        ),
        (
            "DescribeBudgetAction",
            deferred_missing_binding(
                &["AccountId", "BudgetName", "ActionId"],
                "Describes a budget action detail.",
            ),
        ),
        (
            "DescribeBudgetActionHistories",
            deferred_missing_binding(
                &["AccountId", "BudgetName", "ActionId"],
                "Describes a budget action history detail.",
            ),
        ),
        (
            "DescribeBudgetActionsForAccount",
            deferred_missing_binding(
                &["AccountId"],
                "Describes all of the budget actions for an account.",
            ),
        ),
        (
            "DescribeBudgetActionsForBudget",
            deferred_missing_binding(
                &["AccountId", "BudgetName"],
                "Describes all of the budget actions for a budget.",
            ),
        ),
        (
            "DescribeBudgetNotificationsForAccount",
            deferred_missing_binding(
                &["AccountId"],
                "Lists the budget names and notifications that are associated with an account.",
            ),
        ),
        (
            "DescribeBudgetPerformanceHistory",
            deferred_missing_binding(
                &["AccountId", "BudgetName"],
                "Describes the history for DAILY , MONTHLY , and QUARTERLY budgets. Budget history isn't available for ANNUAL budgets.",
            ),
        ),
        (
            "DescribeBudgets",
            OperationOverlay {
                bind: [(path("AccountId")?, Binding::Account)]
                    .into_iter()
                    .collect(),
                queryable: vec![path("BudgetName")?],
                ..read(
                    "Budgets",
                    Identity::Key(vec![path("BudgetName")?]),
                    Scope::Account,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "DescribeNotificationsForBudget",
            deferred_missing_binding(
                &["AccountId", "BudgetName"],
                "Lists the notifications that are associated with a budget.",
            ),
        ),
        (
            "DescribeSubscribersForNotification",
            deferred_missing_binding(
                &["AccountId", "BudgetName", "Notification"],
                "Lists the subscribers that are associated with a notification.",
            ),
        ),
        (
            "ExecuteBudgetAction",
            deferred_missing_binding(
                &["AccountId", "BudgetName", "ActionId", "ExecutionType"],
                "Executes a budget action.",
            ),
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["ResourceARN"],
                "Lists tags associated with a budget or budget action resource.",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["ResourceARN", "ResourceTags"],
                "Creates tags for a budget or budget action resource.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["ResourceARN", "ResourceTagKeys"],
                "Deletes tags associated with a budget or budget action resource.",
            ),
        ),
        (
            "UpdateBudget",
            deferred_missing_binding(
                &["AccountId", "NewBudget"],
                "Updates a budget. You can change every part of a budget except for the budgetName and the calculatedSpend . When you modify a budget, the calculatedSpend drops to zero until Amazon Web Services has new usage data to use for…",
            ),
        ),
        (
            "UpdateBudgetAction",
            deferred_missing_binding(
                &["AccountId", "BudgetName", "ActionId"],
                "Updates a budget action.",
            ),
        ),
        (
            "UpdateNotification",
            deferred_missing_binding(
                &[
                    "AccountId",
                    "BudgetName",
                    "OldNotification",
                    "NewNotification",
                ],
                "Updates a notification.",
            ),
        ),
        (
            "UpdateSubscriber",
            deferred_missing_binding(
                &[
                    "AccountId",
                    "BudgetName",
                    "Notification",
                    "OldSubscriber",
                    "NewSubscriber",
                ],
                "Updates a subscriber.",
            ),
        ),
    ])
}
