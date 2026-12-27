use super::policy;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    policy::finish_empty(
        "kinesis-video-archived-media",
        DEFERRED,
        "Clips, images, media, fragment inventories and playback URLs expose media content/capabilities rather than resource configuration; every operation is denied.",
        &[(policy::DenyReason::Content, CONTENT)],
    )
}

const DEFERRED: &[&str] = &[];

const CONTENT: &[&str] = ops![
    GetClip GetDASHStreamingSessionURL GetHLSStreamingSessionURL GetImages GetMediaForFragmentList ListFragments
];
