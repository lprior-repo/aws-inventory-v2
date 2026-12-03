use super::ivs::tagged_listing;
use super::policy;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let approved = vec![
        ("ListStages", tagged_listing("stages", &["arn"])?),
        (
            "ListEncoderConfigurations",
            tagged_listing("encoderConfigurations", &["arn"])?,
        ),
        (
            "ListStorageConfigurations",
            tagged_listing("storageConfigurations", &["arn"])?,
        ),
        (
            "ListPublicKeys",
            tagged_listing("publicKeys", &["arn", "name"])?,
        ),
        policy::regional_query(
            "ListIngestConfigurations",
            "ingestConfigurations",
            policy::arn("arn")?,
            Some(("nextToken", "nextToken")),
            &["arn", "name", "stageArn"],
        )?,
        (
            "ListCompositions",
            tagged_listing("compositions", &["arn", "stageArn"])?,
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

const DEFERRED: &[&str] = &[
    "GetComposition",
    "GetEncoderConfiguration",
    "GetParticipant",
    "GetPublicKey",
    "GetStage",
    "GetStageSession",
    "GetStorageConfiguration",
    "ListParticipantEvents",
    "ListParticipantReplicas",
    "ListParticipants",
    "ListStageSessions",
    "ListTagsForResource",
];

const MUTATING: &[&str] = &[
    "CreateEncoderConfiguration",
    "CreateIngestConfiguration",
    "CreateParticipantToken",
    "CreateStage",
    "CreateStorageConfiguration",
    "DeleteEncoderConfiguration",
    "DeleteIngestConfiguration",
    "DeletePublicKey",
    "DeleteStage",
    "DeleteStorageConfiguration",
    "DisconnectParticipant",
    "ImportPublicKey",
    "RevokeConnectionToken",
    "StartComposition",
    "StartParticipantReplication",
    "StopComposition",
    "StopParticipantReplication",
    "TagResource",
    "UntagResource",
    "UpdateIngestConfiguration",
    "UpdateStage",
];

const SECRET: &[&str] = &["GetIngestConfiguration"];
