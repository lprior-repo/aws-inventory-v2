reviewed_service! {
    "kinesis-video-archived-media", vec![];
    defer "Clips, images, media, fragment inventories and playback URLs expose media content/capabilities rather than resource configuration; every operation is denied." => [];
    Content => [
        GetClip GetDASHStreamingSessionURL GetHLSStreamingSessionURL GetImages GetMediaForFragmentList
        ListFragments
    ];
}
