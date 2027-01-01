use super::policy;

reviewed_service! {
    "ivs-realtime", vec![
        (
            "ListStages",
            policy::tagged_listing("stages", &policy::NEXT_LOWER, &["arn"])?,
        ),
        (
            "ListEncoderConfigurations",
            policy::tagged_listing("encoderConfigurations", &policy::NEXT_LOWER, &["arn"])?,
        ),
        (
            "ListStorageConfigurations",
            policy::tagged_listing("storageConfigurations", &policy::NEXT_LOWER, &["arn"])?,
        ),
        (
            "ListPublicKeys",
            policy::tagged_listing("publicKeys", &policy::NEXT_LOWER, &["arn", "name"])?,
        ),
        regional!(ListIngestConfigurations => "ingestConfigurations", arn(
            "arn", "name", "stageArn"
        ), policy::NEXT_LOWER)?,
        (
            "ListCompositions",
            policy::tagged_listing("compositions", &policy::NEXT_LOWER, &["arn", "stageArn"])?,
        ),
    ];
    defer "Stage, encoder, storage, public-key, ingest and composition summaries are metadata. Composition destinations contain only lifecycle identifiers/times. Ingest configuration detail returns stream keys and is denied. Participant/session/token paths remain unapproved." => [
        GetComposition GetEncoderConfiguration GetParticipant GetPublicKey GetStage GetStageSession
        GetStorageConfiguration ListParticipantEvents ListParticipantReplicas ListParticipants
        ListStageSessions ListTagsForResource
    ];
    Mutating => [
        CreateEncoderConfiguration CreateIngestConfiguration CreateParticipantToken CreateStage
        CreateStorageConfiguration DeleteEncoderConfiguration DeleteIngestConfiguration DeletePublicKey
        DeleteStage DeleteStorageConfiguration DisconnectParticipant ImportPublicKey
        RevokeConnectionToken StartComposition StartParticipantReplication StopComposition
        StopParticipantReplication TagResource UntagResource UpdateIngestConfiguration UpdateStage
    ];
    Secret => [GetIngestConfiguration];
}
