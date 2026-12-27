use super::support::{inventory_rows, kkey, next_token, reviewed_with_model_deferrals};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "databrew",
        inventory_rows! {
            "ListJobs" => listed("Jobs", kkey(&["Name"]), next_token(),
                &["ResourceArn", "RoleArn", "EncryptionKeyArn", "AccountId", "DatasetName", "Name", "Type", "ProjectName"])
                .tags("Tags"),
            "ListProjects" => listed("Projects", kkey(&["Name"]), next_token(),
                &["ResourceArn", "RoleArn", "AccountId", "DatasetName", "Name", "RecipeName"]).tags("Tags"),
            "ListRulesets" => listed("Rulesets", kkey(&["Name"]), next_token(),
                &["ResourceArn", "AccountId", "Name"]).tags("Tags"),
            "ListSchedules" => listed("Schedules", kkey(&["Name"]), next_token(),
                &["ResourceArn", "AccountId", "Name"]).tags("Tags"),
        }?,
        &[super::s_databrew_decisions_0::ENTRIES],
        &[("ListDatasets", DenyReason::Content)],
        MODEL_DEFERRALS,
    )
}

super::super::lowering::model_deferrals! { pub(super),
    BatchDeleteRecipeVersion, CreateDataset, CreateProfileJob, CreateProject, CreateRecipe,
    CreateRecipeJob, CreateRuleset, CreateSchedule, DeleteDataset, DeleteJob, DeleteProject,
    DeleteRecipeVersion, DeleteRuleset, DeleteSchedule, DescribeDataset, DescribeJob,
    DescribeJobRun, DescribeProject, DescribeRecipe, DescribeRuleset, DescribeSchedule, ListJobRuns,
    ListRecipeVersions, ListTagsForResource, PublishRecipe, SendProjectSessionAction, StartJobRun,
    StartProjectSession, StopJobRun, TagResource, UntagResource, UpdateDataset, UpdateProfileJob,
    UpdateProject, UpdateRecipe, UpdateRecipeJob, UpdateRuleset, UpdateSchedule,
}
