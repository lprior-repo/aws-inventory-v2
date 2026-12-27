use super::support::{Review, arn, corr, inventory_rows, next};

service_policy! {
    "elementalinference", inventory_rows! {
        "ListDictionaries" => listed("dictionaries", arn(), next(),
            &["arn", "id", "name", "status"]),
        "ListFeeds" => listed("feeds", arn(), next(), &["arn", "id", "name", "status"]),
        "ListFunctions" => listed("functions", arn(), next(),
            &["arn", "id", "name", "status"]),
        "ListQuestionSets" => listed("questionSets", arn(), next(),
            &["arn", "id", "name", "latestVersion"]),
        "ListQuestionSetVersions" => bound("versions", corr(&["id"], &["version"]), next(),
            &[("id", "ListQuestionSets", "id")], &["version", "description", "sha256", "lastModifiedAt"]),
        "ListScheduleActions" => bound("scheduleActions", corr(&["id"], &["actionName"]), next(),
            &[("id", "ListFeeds", "id")], &["actionName", "status"]),
    }?;
    defer {
        GetQuestionSet => Review::Requires("id", "Retrieves information about the specified question set at one version. By default, GetQuestionSet returns the DRAFT version. To retrieve a published version, specify questionSetVersion."),
    }
    deny {
        GetDictionary => Content,
    }
    model: MODEL_DEFERRALS;
}

super::super::lowering::model_deferrals! { pub(super),
    AssociateFeed, CreateDictionary, CreateFeed, CreateScheduleAction, DeleteDictionary, DeleteFeed,
    DeleteFeedPolicy, DeleteScheduleAction, DisassociateFeed, ExportDictionaryEntries, GetFeed,
    GetFeedPolicy, GetFixture, ListTagsForResource, PutFeedPolicy, SearchFixtures, TagResource,
    UntagResource, UpdateDictionary, UpdateFeed,
}
