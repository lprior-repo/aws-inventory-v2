use super::policy;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let approved = vec![
        (
            "ListStages",
            policy::tagged_listing("stages", policy::NEXT_LOWER, &["arn"])?,
        ),
        (
            "ListEncoderConfigurations",
            policy::tagged_listing("encoderConfigurations", policy::NEXT_LOWER, &["arn"])?,
        ),
        (
            "ListStorageConfigurations",
            policy::tagged_listing("storageConfigurations", policy::NEXT_LOWER, &["arn"])?,
        ),
        (
            "ListPublicKeys",
            policy::tagged_listing("publicKeys", policy::NEXT_LOWER, &["arn", "name"])?,
        ),
        policy::regional_query(
            "ListIngestConfigurations",
            "ingestConfigurations",
            policy::arn("arn")?,
            policy::NEXT_LOWER,
            &["arn", "name", "stageArn"],
        )?,
        (
            "ListCompositions",
            policy::tagged_listing("compositions", policy::NEXT_LOWER, &["arn", "stageArn"])?,
        ),
    ];
    policy::finish(
        "ivs-realtime",
        approved,
        DEFERRED,
        "Stage, encoder, storage, public-key, ingest and composition summaries are metadata. Composition destinations contain only lifecycle identifiers/times. Ingest configuration detail returns stream keys and is denied. Participant/session/token paths remain unapproved.",
        &[
            (policy::DenyReason::Mutating, MUTATING),
            (policy::DenyReason::Secret, SECRET),
        ],
    )
}

const DEFERRED: &[&str] = ops![
    GetComposition GetEncoderConfiguration GetParticipant GetPublicKey GetStage GetStageSession
    GetStorageConfiguration ListParticipantEvents ListParticipantReplicas ListParticipants ListStageSessions ListTagsForResource
];

const MUTATING: &[&str] = ops![
    CreateEncoderConfiguration CreateIngestConfiguration CreateParticipantToken CreateStage CreateStorageConfiguration DeleteEncoderConfiguration
    DeleteIngestConfiguration DeletePublicKey DeleteStage DeleteStorageConfiguration DisconnectParticipant ImportPublicKey
    RevokeConnectionToken StartComposition StartParticipantReplication StopComposition StopParticipantReplication TagResource
    UntagResource UpdateIngestConfiguration UpdateStage
];

const SECRET: &[&str] = ops![GetIngestConfiguration];
