use super::support::{key_paged, queried, reviewed_with_model_deferrals, tagged};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "databrew",
        vec![
            queried(
                tagged(
                    key_paged("ListJobs", "Jobs", &["Name"], "NextToken")?,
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
                    key_paged("ListProjects", "Projects", &["Name"], "NextToken")?,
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
                    key_paged("ListRulesets", "Rulesets", &["Name"], "NextToken")?,
                    "Tags",
                )?,
                &["ResourceArn", "AccountId", "Name"],
            )?,
            queried(
                tagged(
                    key_paged("ListSchedules", "Schedules", &["Name"], "NextToken")?,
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
