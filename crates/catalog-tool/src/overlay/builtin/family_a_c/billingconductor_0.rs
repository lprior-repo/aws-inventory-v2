service_policy! { "billingconductor";
    calls plans [
        ("ListBillingGroups", list_account_items("BillingGroups")?),
        ("ListCustomLineItems", list_account_items("CustomLineItems")?),
        ("ListPricingPlans", list_account_items("PricingPlans")?),
        ("ListPricingRules", list_account_items("PricingRules")?),
        ("TagResource", deferred_missing_binding(&["ResourceArn", "Tags"], "Associates the specified tags to a resource with the specified resourceArn . If existing tags on a resource are not specified in the request parameters, they are not changed.")),
    ]
    review {
        "AssociatePricingRules" => Requires(&["Arn", "PricingRuleArns"], "Connects an array of PricingRuleArns to a defined PricingPlan . The maximum number PricingRuleArn that can be associated in one call is 30."),
        "ListAccountAssociations" => Output("LinkedAccounts", "This is a paginated call to list linked accounts that are linked to the payer account for the specified time period. If no information is provided, the current billing period is used. The response will optionally include the…"),
        "ListBillingGroupCostReports" => Output("BillingGroupCostReports", "A paginated call to retrieve a summary report of actual Amazon Web Services charges and the calculated Amazon Web Services charges based on the associated pricing plan of a billing group."),
    }
    model [
        AssociateAccounts, BatchAssociateResourcesToCustomLineItem,
        BatchDisassociateResourcesFromCustomLineItem, CreateBillingGroup, CreateCustomLineItem,
        CreatePricingPlan, CreatePricingRule, DeleteBillingGroup, DeleteCustomLineItem,
        DeletePricingPlan, DeletePricingRule, DisassociateAccounts, DisassociatePricingRules,
        GetBillingGroupCostReport, GetBillingTransferPreference, ListCustomLineItemVersions,
        ListPricingPlansAssociatedWithPricingRule, ListPricingRulesAssociatedToPricingPlan,
        ListResourcesAssociatedToCustomLineItem, ListTagsForResource, UntagResource, UpdateBillingGroup,
        UpdateBillingTransferPreference, UpdateCustomLineItem, UpdatePricingPlan, UpdatePricingRule,
    ]
}

fn list_account_items(items: &str) -> Result<OperationOverlay, NameError> {
    Ok(project!(
        read(
            items,
            Identity::Arn(path("Arn")?),
            Scope::Account,
            same_token("NextToken")?
        )?,
        ["Arn"]
    ))
}
