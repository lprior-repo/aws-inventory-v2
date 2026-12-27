use super::policy;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    policy::finish_empty(
        "kinesis-video-media",
        DEFERRED,
        "GetMedia returns a media payload stream, not inventory metadata; every operation is denied.",
        &[(policy::DenyReason::Content, CONTENT)],
    )
}

const DEFERRED: &[&str] = &[];

const CONTENT: &[&str] = ops![GetMedia];
