use super::support::{inventory_rows, karn, reviewed, tok2};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "dynamodb-streams",
        inventory_rows! {
            "ListStreams" => listed("Streams", karn("StreamArn"),
                tok2("ExclusiveStartStreamArn", "LastEvaluatedStreamArn"), &["StreamArn", "TableName"]),
        }?,
        &[super::s_dynamodb_streams_decisions_0::ENTRIES],
        &[
            ("GetRecords", DenyReason::Content),
            ("GetShardIterator", DenyReason::Secret),
        ],
    )
}
