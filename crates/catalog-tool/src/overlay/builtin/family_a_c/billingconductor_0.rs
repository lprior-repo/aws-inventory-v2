use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "AssociateAccounts",
            deferred_missing_binding(
                &["Arn", "AccountIds"],
                "Connects an array of account IDs in a consolidated billing family to a predefined billing group. The account IDs must be a part of the consolidated billing family during the current month, and not already associated with another…",
            ),
        ),
        (
            "AssociatePricingRules",
            deferred_missing_binding(
                &["Arn", "PricingRuleArns"],
                "Connects an array of PricingRuleArns to a defined PricingPlan . The maximum number PricingRuleArn that can be associated in one call is 30.",
            ),
        ),
        (
            "BatchAssociateResourcesToCustomLineItem",
            deferred_missing_binding(
                &["TargetArn", "ResourceArns"],
                "Associates a batch of resources to a percentage custom line item.",
            ),
        ),
        (
            "BatchDisassociateResourcesFromCustomLineItem",
            deferred_missing_binding(
                &["TargetArn", "ResourceArns"],
                "Disassociates a batch of resources from a percentage custom line item.",
            ),
        ),
        (
            "CreateBillingGroup",
            deferred_missing_binding(
                &["Name", "AccountGrouping", "ComputationPreference"],
                "Creates a billing group that resembles a consolidated billing family that Amazon Web Services charges, based off of the predefined pricing plan computation.",
            ),
        ),
        (
            "CreateCustomLineItem",
            deferred_missing_binding(
                &["Name", "Description", "BillingGroupArn", "ChargeDetails"],
                "Creates a custom line item that can be used to create a one-time fixed charge that can be applied to a single billing group for the current or previous billing period. The one-time fixed charge is either a fee or discount.",
            ),
        ),
        (
            "CreatePricingPlan",
            deferred_missing_binding(
                &["Name"],
                "Creates a pricing plan that is used for computing Amazon Web Services charges for billing groups.",
            ),
        ),
        (
            "CreatePricingRule",
            deferred_missing_binding(
                &["Name", "Scope", "Type"],
                "Creates a pricing rule can be associated to a pricing plan, or a set of pricing plans.",
            ),
        ),
        (
            "DeleteBillingGroup",
            deferred_missing_binding(&["Arn"], "Deletes a billing group."),
        ),
        (
            "DeleteCustomLineItem",
            deferred_missing_binding(
                &["Arn"],
                "Deletes the custom line item identified by the given ARN in the current, or previous billing period.",
            ),
        ),
        (
            "DeletePricingPlan",
            deferred_missing_binding(
                &["Arn"],
                "Deletes a pricing plan. The pricing plan must not be associated with any billing groups to delete successfully.",
            ),
        ),
        (
            "DeletePricingRule",
            deferred_missing_binding(
                &["Arn"],
                "Deletes the pricing rule that's identified by the input Amazon Resource Name (ARN).",
            ),
        ),
        (
            "DisassociateAccounts",
            deferred_missing_binding(
                &["Arn", "AccountIds"],
                "Removes the specified list of account IDs from the given billing group.",
            ),
        ),
        (
            "DisassociatePricingRules",
            deferred_missing_binding(
                &["Arn", "PricingRuleArns"],
                "Disassociates a list of pricing rules from a pricing plan.",
            ),
        ),
        (
            "GetBillingGroupCostReport",
            deferred_missing_binding(
                &["Arn"],
                "Retrieves the margin summary report, which includes the Amazon Web Services cost and charged amount (pro forma cost) by Amazon Web Services service for a specific billing group.",
            ),
        ),
        (
            "GetBillingTransferPreference",
            deferred_missing_binding(
                &["ResponsibilityTransferArn"],
                "Retrieves the auto billing group creation preference for a billing transfer.",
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
        (
            "ListBillingGroups",
            OperationOverlay {
                queryable: vec![path("Arn")?],
                ..read(
                    "BillingGroups",
                    Identity::Arn(path("Arn")?),
                    Scope::Account,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListCustomLineItemVersions",
            deferred_missing_binding(
                &["Arn"],
                "A paginated call to get a list of all custom line item versions.",
            ),
        ),
        (
            "ListCustomLineItems",
            OperationOverlay {
                queryable: vec![path("Arn")?],
                ..read(
                    "CustomLineItems",
                    Identity::Arn(path("Arn")?),
                    Scope::Account,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListPricingPlans",
            OperationOverlay {
                queryable: vec![path("Arn")?],
                ..read(
                    "PricingPlans",
                    Identity::Arn(path("Arn")?),
                    Scope::Account,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListPricingPlansAssociatedWithPricingRule",
            deferred_missing_binding(
                &["PricingRuleArn"],
                "A list of the pricing plans that are associated with a pricing rule.",
            ),
        ),
        (
            "ListPricingRules",
            OperationOverlay {
                queryable: vec![path("Arn")?],
                ..read(
                    "PricingRules",
                    Identity::Arn(path("Arn")?),
                    Scope::Account,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListPricingRulesAssociatedToPricingPlan",
            deferred_missing_binding(
                &["PricingPlanArn"],
                "Lists the pricing rules that are associated with a pricing plan.",
            ),
        ),
        (
            "ListResourcesAssociatedToCustomLineItem",
            deferred_missing_binding(
                &["Arn"],
                "List the resources that are associated to a custom line item.",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListTagsForResource",
            deferred_missing_binding(&["ResourceArn"], "A list the tags for a resource."),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["ResourceArn", "Tags"],
                "Associates the specified tags to a resource with the specified resourceArn . If existing tags on a resource are not specified in the request parameters, they are not changed.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["ResourceArn", "TagKeys"],
                "Deletes specified tags from a resource.",
            ),
        ),
        (
            "UpdateBillingGroup",
            deferred_missing_binding(&["Arn"], "This updates an existing billing group."),
        ),
        (
            "UpdateBillingTransferPreference",
            deferred_missing_binding(
                &[
                    "ResponsibilityTransferArn",
                    "AutoBillingTransferBillingGroupCreation",
                ],
                "Sets the auto billing group creation preference for a billing transfer. When the preference is enabled, Billing Conductor automatically creates an indirect billing transfer billing group in your account, with the pricing plan…",
            ),
        ),
        (
            "UpdateCustomLineItem",
            deferred_missing_binding(
                &["Arn"],
                "Update an existing custom line item in the current or previous billing period.",
            ),
        ),
        (
            "UpdatePricingPlan",
            deferred_missing_binding(&["Arn"], "This updates an existing pricing plan."),
        ),
        (
            "UpdatePricingRule",
            deferred_missing_binding(&["Arn"], "Updates an existing pricing rule."),
        ),
    ])
}
