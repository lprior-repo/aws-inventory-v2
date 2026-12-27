use super::policy;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let approved = vec![policy::regional_arn_query(
        "ListStreams",
        "streams",
        "streamArn",
        policy::NEXT_LOWER,
    )?];
    policy::finish(
        "keyspacesstreams",
        approved,
        DEFERRED,
        "Only CDC stream metadata is enumerated; record retrieval and record-position capabilities are denied. Shard-level metadata detail is not yet planned.",
        &[(policy::DenyReason::Content, CONTENT)],
    )
}

const DEFERRED: &[&str] = ops![GetStream];

const CONTENT: &[&str] = ops![
    GetRecords GetShardIterator
];
