use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "AssociatePricingRules",
            deferred_missing_binding(
                &["Arn", "PricingRuleArns"],
                "Connects an array of PricingRuleArns to a defined PricingPlan . The maximum number PricingRuleArn that can be associated in one call is 30.",
            ),
        ),
        (
            "ListAccountAssociations",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is LinkedAccounts; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: This is a paginated call to list linked accounts that are linked to the payer account for the specified time period. If no information is provided, the current billing period is used. The response will optionally include the…",
            ),
        ),
        (
            "ListBillingGroupCostReports",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is BillingGroupCostReports; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: A paginated call to retrieve a summary report of actual Amazon Web Services charges and the calculated Amazon Web Services charges based on the associated pricing plan of a billing group.",
            ),
        ),
        ("ListBillingGroups", list_account_items("BillingGroups")?),
        (
            "ListCustomLineItems",
            list_account_items("CustomLineItems")?,
        ),
        ("ListPricingPlans", list_account_items("PricingPlans")?),
        ("ListPricingRules", list_account_items("PricingRules")?),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![(
        "TagResource",
        deferred_missing_binding(
            &["ResourceArn", "Tags"],
            "Associates the specified tags to a resource with the specified resourceArn . If existing tags on a resource are not specified in the request parameters, they are not changed.",
        ),
    )])
}

fn list_account_items(items: &str) -> Result<OperationOverlay, NameError> {
    Ok(OperationOverlay {
        queryable: vec![path("Arn")?],
        ..read(
            items,
            Identity::Arn(path("Arn")?),
            Scope::Account,
            token("NextToken", "NextToken")?,
        )?
    })
}

pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AssociateAccounts",
    "BatchAssociateResourcesToCustomLineItem",
    "BatchDisassociateResourcesFromCustomLineItem",
    "CreateBillingGroup",
    "CreateCustomLineItem",
    "CreatePricingPlan",
    "CreatePricingRule",
    "DeleteBillingGroup",
    "DeleteCustomLineItem",
    "DeletePricingPlan",
    "DeletePricingRule",
    "DisassociateAccounts",
    "DisassociatePricingRules",
    "GetBillingGroupCostReport",
    "GetBillingTransferPreference",
    "ListCustomLineItemVersions",
    "ListPricingPlansAssociatedWithPricingRule",
    "ListPricingRulesAssociatedToPricingPlan",
    "ListResourcesAssociatedToCustomLineItem",
    "ListTagsForResource",
    "UntagResource",
    "UpdateBillingGroup",
    "UpdateBillingTransferPreference",
    "UpdateCustomLineItem",
    "UpdatePricingPlan",
    "UpdatePricingRule",
];
