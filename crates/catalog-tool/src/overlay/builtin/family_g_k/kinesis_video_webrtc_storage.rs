use super::policy;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    policy::finish_empty(
        "kinesis-video-webrtc-storage",
        DEFERRED,
        "Joining storage/viewer sessions starts or creates streaming session state; every operation is denied.",
        &[(policy::DenyReason::Mutating, MUTATING)],
    )
}

const DEFERRED: &[&str] = &[];

const MUTATING: &[&str] = ops![
    JoinStorageSession JoinStorageSessionAsViewer
];
