use super::support::{arn, corr, inventory_rows, next, reviewed_with_model_deferrals};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "elementalinference",
        inventory_rows! {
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
        }?,
        &[super::s_elementalinference_decisions_0::ENTRIES],
        &[("GetDictionary", DenyReason::Content)],
        MODEL_DEFERRALS,
    )
}

super::super::lowering::model_deferrals! { pub(super),
    AssociateFeed, CreateDictionary, CreateFeed, CreateScheduleAction, DeleteDictionary, DeleteFeed,
    DeleteFeedPolicy, DeleteScheduleAction, DisassociateFeed, ExportDictionaryEntries, GetFeed,
    GetFeedPolicy, GetFixture, ListTagsForResource, PutFeedPolicy, SearchFixtures, TagResource,
    UntagResource, UpdateDictionary, UpdateFeed,
}
