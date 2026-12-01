use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetExport",
            "Required selectors exportArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members exportArn, clientToken, exportStatus, domainName, requestedAt, s3Bucket, s3KeyPrefix, s3SseAlgorithm, s3SseKmsKeyId, s3BucketOwner, failureCode, failureMessage, exportManifest, itemsCount, exportDataCutoffTime. Pinned purpose: Returns information for an existing domain export.",
        ),
        (
            "ListExports",
            "Service route is unconfirmed: the pinned endpoint tests publish only the us-east-1 exception https://sdb.amazonaws.com in the commercial partition, so no published case confirms the regional template https://sdb.{region}.amazonaws.com. Must gain a published commercial-partition regional case or a reviewed routing overlay before enabling; no unverified host is called. Response members exportSummaries (exportArn, exportStatus, requestedAt, domainName), nextToken. Pinned purpose: Lists all exports that were created.",
        ),
    ],
    denied: &[(DenyReason::Mutating, &["StartDomainExport"])],
};
