service_decisions! {
    defer {}
    deny {
        Mutating => [
            StartContentModeration, StartFaceDetection, StartFaceSearch, StartLabelDetection,
            StartMediaAnalysisJob, StartPersonTracking, StartProjectVersion, StartSegmentDetection,
            StartStreamProcessor, StartTextDetection, StopProjectVersion, StopStreamProcessor,
            TagResource, UntagResource, UpdateDatasetEntries, UpdateStreamProcessor,
        ],
    }
}
