use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "CreateBudget",
            &["AccountId", "Budget"],
            "Creates a budget and, if included, notifications and subscribers. Only one of BudgetLimit or PlannedBudgetLimits can be present in the syntax at one time. Use the syntax that matches your use case. The Request Syntax section…",
        ),
        reviewed_missing_binding(
            "CreateBudgetAction",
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
        reviewed_missing_binding(
            "CreateNotification",
            &["AccountId", "BudgetName", "Notification", "Subscribers"],
            "Creates a notification. You must create the budget before you create the associated notification.",
        ),
        reviewed_missing_binding(
            "CreateSubscriber",
            &["AccountId", "BudgetName", "Notification", "Subscriber"],
            "Creates a subscriber. You must create the associated budget and notification before you create the subscriber.",
        ),
        reviewed_missing_binding(
            "DeleteBudget",
            &["AccountId", "BudgetName"],
            "Deletes a budget. You can delete your budget at any time. Deleting a budget also deletes the notifications and subscribers that are associated with that budget.",
        ),
        reviewed_missing_binding(
            "DeleteBudgetAction",
            &["AccountId", "BudgetName", "ActionId"],
            "Deletes a budget action.",
        ),
        reviewed_missing_binding(
            "DeleteNotification",
            &["AccountId", "BudgetName", "Notification"],
            "Deletes a notification. Deleting a notification also deletes the subscribers that are associated with the notification.",
        ),
        reviewed_missing_binding(
            "DeleteSubscriber",
            &["AccountId", "BudgetName", "Notification", "Subscriber"],
            "Deletes a subscriber. Deleting the last subscriber to a notification also deletes the notification.",
        ),
        reviewed_missing_binding(
            "DescribeBudget",
            &["AccountId", "BudgetName"],
            "Describes a budget. The Request Syntax section shows the BudgetLimit syntax. For PlannedBudgetLimits , see the Examples section.",
        ),
        reviewed_missing_binding(
            "DescribeBudgetAction",
            &["AccountId", "BudgetName", "ActionId"],
            "Describes a budget action detail.",
        ),
        reviewed_missing_binding(
            "DescribeBudgetActionHistories",
            &["AccountId", "BudgetName", "ActionId"],
            "Describes a budget action history detail.",
        ),
        reviewed_missing_binding(
            "DescribeBudgetActionsForAccount",
            &["AccountId"],
            "Describes all of the budget actions for an account.",
        ),
        reviewed_missing_binding(
            "DescribeBudgetActionsForBudget",
            &["AccountId", "BudgetName"],
            "Describes all of the budget actions for a budget.",
        ),
        reviewed_missing_binding(
            "DescribeBudgetNotificationsForAccount",
            &["AccountId"],
            "Lists the budget names and notifications that are associated with an account.",
        ),
        reviewed_missing_binding(
            "DescribeBudgetPerformanceHistory",
            &["AccountId", "BudgetName"],
            "Describes the history for DAILY , MONTHLY , and QUARTERLY budgets. Budget history isn't available for ANNUAL budgets.",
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
        reviewed_missing_binding(
            "DescribeNotificationsForBudget",
            &["AccountId", "BudgetName"],
            "Lists the notifications that are associated with a budget.",
        ),
        reviewed_missing_binding(
            "DescribeSubscribersForNotification",
            &["AccountId", "BudgetName", "Notification"],
            "Lists the subscribers that are associated with a notification.",
        ),
        reviewed_missing_binding(
            "ExecuteBudgetAction",
            &["AccountId", "BudgetName", "ActionId", "ExecutionType"],
            "Executes a budget action.",
        ),
        reviewed_missing_binding(
            "ListTagsForResource",
            &["ResourceARN"],
            "Lists tags associated with a budget or budget action resource.",
        ),
        reviewed_missing_binding(
            "TagResource",
            &["ResourceARN", "ResourceTags"],
            "Creates tags for a budget or budget action resource.",
        ),
        reviewed_missing_binding(
            "UntagResource",
            &["ResourceARN", "ResourceTagKeys"],
            "Deletes tags associated with a budget or budget action resource.",
        ),
        reviewed_missing_binding(
            "UpdateBudget",
            &["AccountId", "NewBudget"],
            "Updates a budget. You can change every part of a budget except for the budgetName and the calculatedSpend . When you modify a budget, the calculatedSpend drops to zero until Amazon Web Services has new usage data to use for…",
        ),
        reviewed_missing_binding(
            "UpdateBudgetAction",
            &["AccountId", "BudgetName", "ActionId"],
            "Updates a budget action.",
        ),
        reviewed_missing_binding(
            "UpdateNotification",
            &[
                "AccountId",
                "BudgetName",
                "OldNotification",
                "NewNotification",
            ],
            "Updates a notification.",
        ),
        reviewed_missing_binding(
            "UpdateSubscriber",
            &[
                "AccountId",
                "BudgetName",
                "Notification",
                "OldSubscriber",
                "NewSubscriber",
            ],
            "Updates a subscriber.",
        ),
    ])
}
