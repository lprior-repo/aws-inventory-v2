use super::support::{bound, entries, karn, listed, reviewed, tok};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "dsql",
        entries(&[
            listed(
                "ListClusters",
                "clusters",
                karn("arn"),
                tok("nextToken"),
                &["arn", "identifier"],
            ),
            bound(
                "ListStreams",
                "streams",
                karn("arn"),
                tok("nextToken"),
                &[("clusterIdentifier", "ListClusters", "identifier")],
                &["arn", "clusterIdentifier", "streamIdentifier"],
            ),
        ])?,
        &[super::s_dsql_decisions_0::ENTRIES],
        &[],
    )
}
