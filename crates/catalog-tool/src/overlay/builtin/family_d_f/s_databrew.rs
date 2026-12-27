use super::support::{entries, kkey, op, reviewed_with_model_deferrals, tok2};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "databrew",
        entries(&[
            op(
                "ListJobs",
                "Jobs",
                kkey(&["Name"]),
                tok2("NextToken", "NextToken"),
            )
            .tags("Tags")
            .query(&[
                "ResourceArn",
                "RoleArn",
                "EncryptionKeyArn",
                "AccountId",
                "DatasetName",
                "Name",
                "Type",
                "ProjectName",
            ]),
            op(
                "ListProjects",
                "Projects",
                kkey(&["Name"]),
                tok2("NextToken", "NextToken"),
            )
            .tags("Tags")
            .query(&[
                "ResourceArn",
                "RoleArn",
                "AccountId",
                "DatasetName",
                "Name",
                "RecipeName",
            ]),
            op(
                "ListRulesets",
                "Rulesets",
                kkey(&["Name"]),
                tok2("NextToken", "NextToken"),
            )
            .tags("Tags")
            .query(&["ResourceArn", "AccountId", "Name"]),
            op(
                "ListSchedules",
                "Schedules",
                kkey(&["Name"]),
                tok2("NextToken", "NextToken"),
            )
            .tags("Tags")
            .query(&["ResourceArn", "AccountId", "Name"]),
        ])?,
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
