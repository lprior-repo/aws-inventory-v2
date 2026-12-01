use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[],
    denied: &[(
        DenyReason::Mutating,
        &[
            "StartContentModeration",
            "StartFaceDetection",
            "StartFaceSearch",
            "StartLabelDetection",
            "StartMediaAnalysisJob",
            "StartPersonTracking",
            "StartProjectVersion",
            "StartSegmentDetection",
            "StartStreamProcessor",
            "StartTextDetection",
            "StopProjectVersion",
            "StopStreamProcessor",
            "TagResource",
            "UntagResource",
            "UpdateDatasetEntries",
            "UpdateStreamProcessor",
        ],
    )],
};
