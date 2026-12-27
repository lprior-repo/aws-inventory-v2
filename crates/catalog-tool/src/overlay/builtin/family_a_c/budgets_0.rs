service_policy! { "budgets";
    calls plans [
        ("DescribeBudgets", OperationOverlay {
                bind: [(path("AccountId")?, Binding::Account)]
                    .into_iter()
                    .collect(),
                queryable: vec![path("BudgetName")?],
                ..read(
                    "Budgets",
                    Identity::Key(vec![path("BudgetName")?]),
                    Scope::Account,
                    same_token("NextToken")?,
                )?
            }),
    ]
    review {
        "CreateBudget" => Requires(&["AccountId", "Budget"], "Creates a budget and, if included, notifications and subscribers. Only one of BudgetLimit or PlannedBudgetLimits can be present in the syntax at one time. Use the syntax that matches your use case. The Request Syntax section…"),
        "CreateBudgetAction" => Requires(&["AccountId", "BudgetName", "NotificationType", "ActionType", "ActionThreshold", "Definition", "ExecutionRoleArn", "ApprovalModel", "Subscribers"], "Creates a budget action."),
        "CreateNotification" => Requires(&["AccountId", "BudgetName", "Notification", "Subscribers"], "Creates a notification. You must create the budget before you create the associated notification."),
        "CreateSubscriber" => Requires(&["AccountId", "BudgetName", "Notification", "Subscriber"], "Creates a subscriber. You must create the associated budget and notification before you create the subscriber."),
        "DeleteBudget" => Requires(&["AccountId", "BudgetName"], "Deletes a budget. You can delete your budget at any time. Deleting a budget also deletes the notifications and subscribers that are associated with that budget."),
        "DeleteBudgetAction" => Requires(&["AccountId", "BudgetName", "ActionId"], "Deletes a budget action."),
        "DeleteNotification" => Requires(&["AccountId", "BudgetName", "Notification"], "Deletes a notification. Deleting a notification also deletes the subscribers that are associated with the notification."),
        "DeleteSubscriber" => Requires(&["AccountId", "BudgetName", "Notification", "Subscriber"], "Deletes a subscriber. Deleting the last subscriber to a notification also deletes the notification."),
        "DescribeBudget" => Requires(&["AccountId", "BudgetName"], "Describes a budget. The Request Syntax section shows the BudgetLimit syntax. For PlannedBudgetLimits , see the Examples section."),
        "DescribeBudgetAction" => Requires(&["AccountId", "BudgetName", "ActionId"], "Describes a budget action detail."),
        "DescribeBudgetActionHistories" => Requires(&["AccountId", "BudgetName", "ActionId"], "Describes a budget action history detail."),
        "DescribeBudgetActionsForAccount" => Requires(&["AccountId"], "Describes all of the budget actions for an account."),
        "DescribeBudgetActionsForBudget" => Requires(&["AccountId", "BudgetName"], "Describes all of the budget actions for a budget."),
        "DescribeBudgetNotificationsForAccount" => Requires(&["AccountId"], "Lists the budget names and notifications that are associated with an account."),
        "DescribeBudgetPerformanceHistory" => Requires(&["AccountId", "BudgetName"], "Describes the history for DAILY , MONTHLY , and QUARTERLY budgets. Budget history isn't available for ANNUAL budgets."),
        "DescribeNotificationsForBudget" => Requires(&["AccountId", "BudgetName"], "Lists the notifications that are associated with a budget."),
        "DescribeSubscribersForNotification" => Requires(&["AccountId", "BudgetName", "Notification"], "Lists the subscribers that are associated with a notification."),
        "ExecuteBudgetAction" => Requires(&["AccountId", "BudgetName", "ActionId", "ExecutionType"], "Executes a budget action."),
        "ListTagsForResource" => Requires(&["ResourceARN"], "Lists tags associated with a budget or budget action resource."),
        "TagResource" => Requires(&["ResourceARN", "ResourceTags"], "Creates tags for a budget or budget action resource."),
        "UntagResource" => Requires(&["ResourceARN", "ResourceTagKeys"], "Deletes tags associated with a budget or budget action resource."),
        "UpdateBudget" => Requires(&["AccountId", "NewBudget"], "Updates a budget. You can change every part of a budget except for the budgetName and the calculatedSpend . When you modify a budget, the calculatedSpend drops to zero until Amazon Web Services has new usage data to use for…"),
        "UpdateBudgetAction" => Requires(&["AccountId", "BudgetName", "ActionId"], "Updates a budget action."),
        "UpdateNotification" => Requires(&["AccountId", "BudgetName", "OldNotification", "NewNotification"], "Updates a notification."),
        "UpdateSubscriber" => Requires(&["AccountId", "BudgetName", "Notification", "OldSubscriber", "NewSubscriber"], "Updates a subscriber."),
    }
}
