use super::support::{Review, inventory_rows, kkey, next_token};

service_policy! {
    "databrew", inventory_rows! {
        "ListJobs" => listed("Jobs", kkey(&["Name"]), next_token(),
            &["ResourceArn", "RoleArn", "EncryptionKeyArn", "AccountId", "DatasetName", "Name", "Type", "ProjectName"])
            .tags("Tags"),
        "ListProjects" => listed("Projects", kkey(&["Name"]), next_token(),
            &["ResourceArn", "RoleArn", "AccountId", "DatasetName", "Name", "RecipeName"]).tags("Tags"),
        "ListRulesets" => listed("Rulesets", kkey(&["Name"]), next_token(),
            &["ResourceArn", "AccountId", "Name"]).tags("Tags"),
        "ListSchedules" => listed("Schedules", kkey(&["Name"]), next_token(),
            &["ResourceArn", "AccountId", "Name"]).tags("Tags"),
    }?;
    defer {
        ListRecipes => Review::Custom("Recipe includes Steps[].Action.Parameters and ConditionExpressions; recipe transformation bodies are customer content, not a metadata-only summary.", "Lists all of the DataBrew recipes that are defined."),
    }
    deny {
        ListDatasets => Content,
    }
    model: MODEL_DEFERRALS;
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
