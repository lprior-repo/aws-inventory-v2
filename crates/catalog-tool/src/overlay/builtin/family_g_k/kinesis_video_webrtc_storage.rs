reviewed_service! {
    "kinesis-video-webrtc-storage", vec![];
    defer "Joining storage/viewer sessions starts or creates streaming session state; every operation is denied." => [];
    Mutating => [JoinStorageSession JoinStorageSessionAsViewer];
}
