use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "BatchCreateBillScenarioCommitmentModification",
            deferred_missing_binding(
                &["billScenarioId", "commitmentModifications"],
                "Create Compute Savings Plans, EC2 Instance Savings Plans, or EC2 Reserved Instances commitments that you want to model in a Bill Scenario. The BatchCreateBillScenarioCommitmentModification operation doesn't have its own IAM…",
            ),
        ),
        (
            "BatchCreateBillScenarioUsageModification",
            deferred_missing_binding(
                &["billScenarioId", "usageModifications"],
                "Create Amazon Web Services service usage that you want to model in a Bill Scenario. The BatchCreateBillScenarioUsageModification operation doesn't have its own IAM permission. To authorize this operation for Amazon Web Services…",
            ),
        ),
        (
            "BatchCreateWorkloadEstimateUsage",
            deferred_missing_binding(
                &["workloadEstimateId", "usage"],
                "Create Amazon Web Services service usage that you want to model in a Workload Estimate. The BatchCreateWorkloadEstimateUsage operation doesn't have its own IAM permission. To authorize this operation for Amazon Web Services…",
            ),
        ),
        (
            "BatchDeleteBillScenarioCommitmentModification",
            deferred_missing_binding(
                &["billScenarioId", "ids"],
                "Delete commitment that you have created in a Bill Scenario. You can only delete a commitment that you had added and cannot model deletion (or removal) of a existing commitment. If you want model deletion of an existing…",
            ),
        ),
        (
            "BatchDeleteBillScenarioUsageModification",
            deferred_missing_binding(
                &["billScenarioId", "ids"],
                "Delete usage that you have created in a Bill Scenario. You can only delete usage that you had added and cannot model deletion (or removal) of a existing usage. If you want model removal of an existing usage, see…",
            ),
        ),
        (
            "BatchDeleteWorkloadEstimateUsage",
            deferred_missing_binding(
                &["workloadEstimateId", "ids"],
                "Delete usage that you have created in a Workload estimate. You can only delete usage that you had added and cannot model deletion (or removal) of a existing usage. If you want model removal of an existing usage, see…",
            ),
        ),
        (
            "BatchUpdateBillScenarioCommitmentModification",
            deferred_missing_binding(
                &["billScenarioId", "commitmentModifications"],
                "Update a newly added or existing commitment. You can update the commitment group based on a commitment ID and a Bill scenario ID. The BatchUpdateBillScenarioCommitmentModification operation doesn't have its own IAM permission. To…",
            ),
        ),
        (
            "BatchUpdateBillScenarioUsageModification",
            deferred_missing_binding(
                &["billScenarioId", "usageModifications"],
                "Update a newly added or existing usage lines. You can update the usage amounts, usage hour, and usage group based on a usage ID and a Bill scenario ID. The BatchUpdateBillScenarioUsageModification operation doesn't have its own…",
            ),
        ),
        (
            "BatchUpdateWorkloadEstimateUsage",
            deferred_missing_binding(
                &["workloadEstimateId", "usage"],
                "Update a newly added or existing usage lines. You can update the usage amounts and usage group based on a usage ID and a Workload estimate ID. The BatchUpdateWorkloadEstimateUsage operation doesn't have its own IAM permission. To…",
            ),
        ),
        (
            "CreateBillEstimate",
            deferred_missing_binding(
                &["billScenarioId", "name"],
                "Create a Bill estimate from a Bill scenario. In the Bill scenario you can model usage addition, usage changes, and usage removal. You can also model commitment addition and commitment removal. After all changes in a Bill scenario…",
            ),
        ),
        (
            "CreateBillScenario",
            deferred_missing_binding(
                &["name"],
                "Creates a new bill scenario to model potential changes to Amazon Web Services usage and costs.",
            ),
        ),
        (
            "CreateWorkloadEstimate",
            deferred_missing_binding(
                &["name"],
                "Creates a new workload estimate to model costs for a specific workload.",
            ),
        ),
        (
            "DeleteBillEstimate",
            deferred_missing_binding(&["identifier"], "Deletes an existing bill estimate."),
        ),
        (
            "DeleteBillScenario",
            deferred_missing_binding(&["identifier"], "Deletes an existing bill scenario."),
        ),
        (
            "DeleteWorkloadEstimate",
            deferred_missing_binding(&["identifier"], "Deletes an existing workload estimate."),
        ),
        (
            "GetBillEstimate",
            deferred_missing_binding(
                &["identifier"],
                "Retrieves details of a specific bill estimate.",
            ),
        ),
        (
            "GetBillScenario",
            deferred_missing_binding(
                &["identifier"],
                "Retrieves details of a specific bill scenario.",
            ),
        ),
        (
            "GetPreferences",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is managementAccountRateTypeSelections, memberAccountRateTypeSelections, standaloneAccountRateTypeSelections; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Retrieves the current preferences for Pricing Calculator.",
            ),
        ),
        (
            "GetUsageLinesEstimatedCost",
            deferred(
                "Estimates the cost of usage lines; a cost estimate is not a resource, so this operation is not inventory collection. Model: Retrieves the estimated cost of a list of usage lines.",
            ),
        ),
        (
            "GetWorkloadEstimate",
            deferred_missing_binding(
                &["identifier"],
                "Retrieves details of a specific workload estimate.",
            ),
        ),
        (
            "ListBillEstimateCommitments",
            deferred_missing_binding(
                &["billEstimateId"],
                "Lists the commitments associated with a bill estimate.",
            ),
        ),
        (
            "ListBillEstimateInputCommitmentModifications",
            deferred_missing_binding(
                &["billEstimateId"],
                "Lists the input commitment modifications associated with a bill estimate.",
            ),
        ),
        (
            "ListBillEstimateInputUsageModifications",
            deferred_missing_binding(
                &["billEstimateId"],
                "Lists the input usage modifications associated with a bill estimate.",
            ),
        ),
        (
            "ListBillEstimateLineItems",
            deferred_missing_binding(
                &["billEstimateId"],
                "Lists the line items associated with a bill estimate.",
            ),
        ),
        (
            "ListBillEstimates",
            OperationOverlay {
                queryable: vec![path("id")?],
                ..read(
                    "items",
                    Identity::Key(vec![path("id")?]),
                    Scope::Account,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListBillScenarioCommitmentModifications",
            deferred_missing_binding(
                &["billScenarioId"],
                "Lists the commitment modifications associated with a bill scenario.",
            ),
        ),
        (
            "ListBillScenarioUsageModifications",
            deferred_missing_binding(
                &["billScenarioId"],
                "Lists the usage modifications associated with a bill scenario.",
            ),
        ),
        (
            "ListBillScenarios",
            OperationOverlay {
                queryable: vec![path("id")?],
                ..read(
                    "items",
                    Identity::Key(vec![path("id")?]),
                    Scope::Account,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["arn"],
                "Lists all tags associated with a specified resource.",
            ),
        ),
        (
            "ListWorkloadEstimateUsage",
            deferred_missing_binding(
                &["workloadEstimateId"],
                "Lists the usage associated with a workload estimate.",
            ),
        ),
        (
            "ListWorkloadEstimates",
            OperationOverlay {
                queryable: vec![path("id")?],
                ..read(
                    "items",
                    Identity::Key(vec![path("id")?]),
                    Scope::Account,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "TagResource",
            deferred_missing_binding(
                &["arn", "tags"],
                "Adds one or more tags to a specified resource.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["arn", "tagKeys"],
                "Removes one or more tags from a specified resource.",
            ),
        ),
        (
            "UpdateBillEstimate",
            deferred_missing_binding(&["identifier"], "Updates an existing bill estimate."),
        ),
        (
            "UpdateBillScenario",
            deferred_missing_binding(&["identifier"], "Updates an existing bill scenario."),
        ),
        (
            "UpdatePreferences",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is managementAccountRateTypeSelections, memberAccountRateTypeSelections, standaloneAccountRateTypeSelections; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Updates the preferences for Pricing Calculator.",
            ),
        ),
        (
            "UpdateWorkloadEstimate",
            deferred_missing_binding(&["identifier"], "Updates an existing workload estimate."),
        ),
    ])
}
