service_policy! { "bcm-pricing-calculator";
    calls plans [
        ("ListBillEstimates", list_pricing_items()?),
        ("ListBillScenarios", list_pricing_items()?),
        ("ListWorkloadEstimates", list_pricing_items()?),
        ("GetUsageLinesEstimatedCost", deferred("Estimates the cost of usage lines; a cost estimate is not a resource, so this operation is not inventory collection. Model: Retrieves the estimated cost of a list of usage lines.")),
        ("UpdatePreferences", deferred("No safe resource collection plan is approved for this modeled operation. Its output is managementAccountRateTypeSelections, memberAccountRateTypeSelections, standaloneAccountRateTypeSelections; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Updates the preferences for Pricing Calculator.")),
    ]
    review {
        "GetPreferences" => Output("managementAccountRateTypeSelections, memberAccountRateTypeSelections, standaloneAccountRateTypeSelections", "Retrieves the current preferences for Pricing Calculator."),
    }
    model [
        BatchCreateBillScenarioCommitmentModification, BatchCreateBillScenarioUsageModification,
        BatchCreateWorkloadEstimateUsage, BatchDeleteBillScenarioCommitmentModification,
        BatchDeleteBillScenarioUsageModification, BatchDeleteWorkloadEstimateUsage,
        BatchUpdateBillScenarioCommitmentModification, BatchUpdateBillScenarioUsageModification,
        BatchUpdateWorkloadEstimateUsage, CreateBillEstimate, CreateBillScenario,
        CreateWorkloadEstimate, DeleteBillEstimate, DeleteBillScenario, DeleteWorkloadEstimate,
        GetBillEstimate, GetBillScenario, GetWorkloadEstimate, ListBillEstimateCommitments,
        ListBillEstimateInputCommitmentModifications, ListBillEstimateInputUsageModifications,
        ListBillEstimateLineItems, ListBillScenarioCommitmentModifications,
        ListBillScenarioUsageModifications, ListTagsForResource, ListWorkloadEstimateUsage, TagResource,
        UntagResource, UpdateBillEstimate, UpdateBillScenario, UpdateWorkloadEstimate,
    ]
}

fn list_pricing_items() -> Result<OperationOverlay, NameError> {
    Ok(project!(
        read(
            "items",
            Identity::Key(vec![path("id")?]),
            Scope::Account,
            same_token("nextToken")?
        )?,
        ["id"]
    ))
}
