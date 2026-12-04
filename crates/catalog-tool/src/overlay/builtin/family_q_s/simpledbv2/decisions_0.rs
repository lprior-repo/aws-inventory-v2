use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[(
        "ListExports",
        "Service route is unconfirmed: the pinned endpoint tests publish only the us-east-1 exception https://sdb.amazonaws.com in the commercial partition, so no published case confirms the regional template https://sdb.{region}.amazonaws.com. Must gain a published commercial-partition regional case or a reviewed routing overlay before enabling; no unverified host is called. Response members exportSummaries (exportArn, exportStatus, requestedAt, domainName), nextToken. Pinned purpose: Lists all exports that were created.",
    )],
    denied: &[(DenyReason::Mutating, &["StartDomainExport"])],
};
