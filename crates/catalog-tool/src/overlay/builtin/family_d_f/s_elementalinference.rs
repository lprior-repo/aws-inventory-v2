use super::support::{corr, entries, karn, op, reviewed_with_model_deferrals, tok};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "elementalinference",
        entries(&[
            op(
                "ListDictionaries",
                "dictionaries",
                karn("arn"),
                tok("nextToken"),
            )
            .query(&["arn", "id", "name", "status"]),
            op("ListFeeds", "feeds", karn("arn"), tok("nextToken"))
                .query(&["arn", "id", "name", "status"]),
            op("ListFunctions", "functions", karn("arn"), tok("nextToken"))
                .query(&["arn", "id", "name", "status"]),
            op(
                "ListQuestionSets",
                "questionSets",
                karn("arn"),
                tok("nextToken"),
            )
            .query(&["arn", "id", "name", "latestVersion"]),
            op(
                "ListQuestionSetVersions",
                "versions",
                corr(&["id"], &["version"]),
                tok("nextToken"),
            )
            .bind(&[("id", "ListQuestionSets", "id")])
            .query(&["version", "description", "sha256", "lastModifiedAt"]),
            op(
                "ListScheduleActions",
                "scheduleActions",
                corr(&["id"], &["actionName"]),
                tok("nextToken"),
            )
            .bind(&[("id", "ListFeeds", "id")])
            .query(&["actionName", "status"]),
        ])?,
        &[super::s_elementalinference_decisions_0::ENTRIES],
        &[("GetDictionary", DenyReason::Content)],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AssociateFeed",
    "CreateDictionary",
    "CreateFeed",
    "CreateScheduleAction",
    "DeleteDictionary",
    "DeleteFeed",
    "DeleteFeedPolicy",
    "DeleteScheduleAction",
    "DisassociateFeed",
    "ExportDictionaryEntries",
    "GetFeed",
    "GetFeedPolicy",
    "GetFixture",
    "ListTagsForResource",
    "PutFeedPolicy",
    "SearchFixtures",
    "TagResource",
    "UntagResource",
    "UpdateDictionary",
    "UpdateFeed",
];
