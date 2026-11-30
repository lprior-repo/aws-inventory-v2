use super::support::{arn, inventory, queried, reviewed_with_model_deferrals, token};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "elementalinference",
        vec![
            queried(
                inventory(
                    "ListDictionaries",
                    "dictionaries",
                    arn("arn")?,
                    token("nextToken", "nextToken")?,
                )?,
                &["arn", "id", "name", "status"],
            )?,
            queried(
                inventory(
                    "ListFeeds",
                    "feeds",
                    arn("arn")?,
                    token("nextToken", "nextToken")?,
                )?,
                &["arn", "id", "name", "status"],
            )?,
        ],
        &[],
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
    "ListScheduleActions",
    "ListTagsForResource",
    "PutFeedPolicy",
    "SearchFixtures",
    "TagResource",
    "UntagResource",
    "UpdateDictionary",
    "UpdateFeed",
];
