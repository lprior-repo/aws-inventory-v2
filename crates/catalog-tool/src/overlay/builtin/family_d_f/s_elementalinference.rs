use super::support::{arn, bound, correlated, inventory, queried, reviewed, token};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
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
            queried(
                inventory(
                    "ListFunctions",
                    "functions",
                    arn("arn")?,
                    token("nextToken", "nextToken")?,
                )?,
                &["arn", "id", "name", "status"],
            )?,
            queried(
                inventory(
                    "ListQuestionSets",
                    "questionSets",
                    arn("arn")?,
                    token("nextToken", "nextToken")?,
                )?,
                &["arn", "id", "name", "latestVersion"],
            )?,
            queried(
                bound(
                    inventory(
                        "ListQuestionSetVersions",
                        "versions",
                        correlated(&["id"], &["version"])?,
                        token("nextToken", "nextToken")?,
                    )?,
                    &[("id", "ListQuestionSets", "id")],
                )?,
                &["version", "description", "sha256", "lastModifiedAt"],
            )?,
            queried(
                bound(
                    inventory(
                        "ListScheduleActions",
                        "scheduleActions",
                        correlated(&["id"], &["actionName"])?,
                        token("nextToken", "nextToken")?,
                    )?,
                    &[("id", "ListFeeds", "id")],
                )?,
                &["actionName", "status"],
            )?,
        ],
        &[super::s_elementalinference_decisions_0::ENTRIES],
        &[("GetDictionary", DenyReason::Content)],
    )
}
