reviewed_service! {
    "kinesis-video-media", vec![];
    defer "GetMedia returns a media payload stream, not inventory metadata; every operation is denied." => [];
    Content => [GetMedia];
}
