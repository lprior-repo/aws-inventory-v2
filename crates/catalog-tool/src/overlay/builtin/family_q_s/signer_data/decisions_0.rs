use super::super::construction::Decisions;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[(
        "GetRevocationStatus",
        "Required selectors signatureTimestamp, platformId, profileVersionArn, jobArn, certificateHashes are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members revokedEntities. Pinned purpose: Retrieves the revocation status for a signed artifact by checking if the signing profile, job, or certificate has been revoked.",
    )],
    denied: &[],
};
