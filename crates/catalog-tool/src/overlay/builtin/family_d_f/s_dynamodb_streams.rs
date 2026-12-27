use super::support::{entries, karn, op, reviewed, tok2};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "dynamodb-streams",
        entries(&[op(
            "ListStreams",
            "Streams",
            karn("StreamArn"),
            tok2("ExclusiveStartStreamArn", "LastEvaluatedStreamArn"),
        )
        .query(&["StreamArn", "TableName"])])?,
        &[super::s_dynamodb_streams_decisions_0::ENTRIES],
        &[
            ("GetRecords", DenyReason::Content),
            ("GetShardIterator", DenyReason::Secret),
        ],
    )
}
