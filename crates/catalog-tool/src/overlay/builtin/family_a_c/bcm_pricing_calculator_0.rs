use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetPreferences",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is managementAccountRateTypeSelections, memberAccountRateTypeSelections, standaloneAccountRateTypeSelections; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Retrieves the current preferences for Pricing Calculator.",
            ),
        ),
        ("ListBillEstimates", list_pricing_items()?),
        ("ListBillScenarios", list_pricing_items()?),
        ("ListWorkloadEstimates", list_pricing_items()?),
        (
            "GetUsageLinesEstimatedCost",
            deferred(
                "Estimates the cost of usage lines; a cost estimate is not a resource, so this operation is not inventory collection. Model: Retrieves the estimated cost of a list of usage lines.",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![(
        "UpdatePreferences",
        deferred(
            "No safe resource collection plan is approved for this modeled operation. Its output is managementAccountRateTypeSelections, memberAccountRateTypeSelections, standaloneAccountRateTypeSelections; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Updates the preferences for Pricing Calculator.",
        ),
    )])
}

fn list_pricing_items() -> Result<OperationOverlay, NameError> {
    Ok(OperationOverlay {
        queryable: vec![path("id")?],
        ..read(
            "items",
            Identity::Key(vec![path("id")?]),
            Scope::Account,
            token("nextToken", "nextToken")?,
        )?
    })
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "BatchCreateBillScenarioCommitmentModification",
    "BatchCreateBillScenarioUsageModification",
    "BatchCreateWorkloadEstimateUsage",
    "BatchDeleteBillScenarioCommitmentModification",
    "BatchDeleteBillScenarioUsageModification",
    "BatchDeleteWorkloadEstimateUsage",
    "BatchUpdateBillScenarioCommitmentModification",
    "BatchUpdateBillScenarioUsageModification",
    "BatchUpdateWorkloadEstimateUsage",
    "CreateBillEstimate",
    "CreateBillScenario",
    "CreateWorkloadEstimate",
    "DeleteBillEstimate",
    "DeleteBillScenario",
    "DeleteWorkloadEstimate",
    "GetBillEstimate",
    "GetBillScenario",
    "GetWorkloadEstimate",
    "ListBillEstimateCommitments",
    "ListBillEstimateInputCommitmentModifications",
    "ListBillEstimateInputUsageModifications",
    "ListBillEstimateLineItems",
    "ListBillScenarioCommitmentModifications",
    "ListBillScenarioUsageModifications",
    "ListTagsForResource",
    "ListWorkloadEstimateUsage",
    "TagResource",
    "UntagResource",
    "UpdateBillEstimate",
    "UpdateBillScenario",
    "UpdateWorkloadEstimate",
];
