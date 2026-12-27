reviewed_service! {
    "kinesis-video-signaling", vec![];
    defer "ICE configuration discloses username/password credentials and Alexa offer sends signaling content; every operation is denied." => [];
    Mutating => [SendAlexaOfferToMaster];
    Secret => [GetIceServerConfig];
}
