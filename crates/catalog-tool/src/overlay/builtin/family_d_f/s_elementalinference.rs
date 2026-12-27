use super::support::{corr, inventory_rows, karn, reviewed_with_model_deferrals, tok};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "elementalinference",
        inventory_rows! {
            "ListDictionaries" => listed("dictionaries", karn("arn"), tok("nextToken"),
                &["arn", "id", "name", "status"]),
            "ListFeeds" => listed("feeds", karn("arn"), tok("nextToken"), &["arn", "id", "name", "status"]),
            "ListFunctions" => listed("functions", karn("arn"), tok("nextToken"),
                &["arn", "id", "name", "status"]),
            "ListQuestionSets" => listed("questionSets", karn("arn"), tok("nextToken"),
                &["arn", "id", "name", "latestVersion"]),
            "ListQuestionSetVersions" => bound("versions", corr(&["id"], &["version"]), tok("nextToken"),
                &[("id", "ListQuestionSets", "id")], &["version", "description", "sha256", "lastModifiedAt"]),
            "ListScheduleActions" => bound("scheduleActions", corr(&["id"], &["actionName"]), tok("nextToken"),
                &[("id", "ListFeeds", "id")], &["actionName", "status"]),
        }?,
        &[super::s_elementalinference_decisions_0::ENTRIES],
        &[("GetDictionary", DenyReason::Content)],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
super::super::lowering::model_deferrals! { pub(super),
    AssociateFeed, CreateDictionary, CreateFeed, CreateScheduleAction, DeleteDictionary, DeleteFeed,
    DeleteFeedPolicy, DeleteScheduleAction, DisassociateFeed, ExportDictionaryEntries, GetFeed,
    GetFeedPolicy, GetFixture, ListTagsForResource, PutFeedPolicy, SearchFixtures, TagResource,
    UntagResource, UpdateDictionary, UpdateFeed,
}
