use super::support::{inventory, key, queried, reviewed_with_model_deferrals, tagged, token};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "databrew",
        vec![
            queried(
                tagged(
                    inventory(
                        "ListJobs",
                        "Jobs",
                        key(&["Name"])?,
                        token("NextToken", "NextToken")?,
                    )?,
                    "Tags",
                )?,
                &[
                    "ResourceArn",
                    "RoleArn",
                    "EncryptionKeyArn",
                    "AccountId",
                    "DatasetName",
                    "Name",
                    "Type",
                    "ProjectName",
                ],
            )?,
            queried(
                tagged(
                    inventory(
                        "ListProjects",
                        "Projects",
                        key(&["Name"])?,
                        token("NextToken", "NextToken")?,
                    )?,
                    "Tags",
                )?,
                &[
                    "ResourceArn",
                    "RoleArn",
                    "AccountId",
                    "DatasetName",
                    "Name",
                    "RecipeName",
                ],
            )?,
            queried(
                tagged(
                    inventory(
                        "ListRulesets",
                        "Rulesets",
                        key(&["Name"])?,
                        token("NextToken", "NextToken")?,
                    )?,
                    "Tags",
                )?,
                &["ResourceArn", "AccountId", "Name"],
            )?,
            queried(
                tagged(
                    inventory(
                        "ListSchedules",
                        "Schedules",
                        key(&["Name"])?,
                        token("NextToken", "NextToken")?,
                    )?,
                    "Tags",
                )?,
                &["ResourceArn", "AccountId", "Name"],
            )?,
        ],
        &[super::s_databrew_decisions_0::ENTRIES],
        &[("ListDatasets", DenyReason::Content)],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "BatchDeleteRecipeVersion",
    "CreateDataset",
    "CreateProfileJob",
    "CreateProject",
    "CreateRecipe",
    "CreateRecipeJob",
    "CreateRuleset",
    "CreateSchedule",
    "DeleteDataset",
    "DeleteJob",
    "DeleteProject",
    "DeleteRecipeVersion",
    "DeleteRuleset",
    "DeleteSchedule",
    "DescribeDataset",
    "DescribeJob",
    "DescribeJobRun",
    "DescribeProject",
    "DescribeRecipe",
    "DescribeRuleset",
    "DescribeSchedule",
    "ListJobRuns",
    "ListRecipeVersions",
    "ListTagsForResource",
    "PublishRecipe",
    "SendProjectSessionAction",
    "StartJobRun",
    "StartProjectSession",
    "StopJobRun",
    "TagResource",
    "UntagResource",
    "UpdateDataset",
    "UpdateProfileJob",
    "UpdateProject",
    "UpdateRecipe",
    "UpdateRecipeJob",
    "UpdateRuleset",
    "UpdateSchedule",
];
