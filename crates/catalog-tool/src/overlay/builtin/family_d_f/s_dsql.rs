use super::support::{arn, bound, entries, listed, next, reviewed};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "dsql",
        entries(&[
            listed(
                "ListClusters",
                "clusters",
                arn(),
                next(),
                &["arn", "identifier"],
            ),
            bound(
                "ListStreams",
                "streams",
                arn(),
                next(),
                &[("clusterIdentifier", "ListClusters", "identifier")],
                &["arn", "clusterIdentifier", "streamIdentifier"],
            ),
        ])?,
        &[super::s_dsql_decisions_0::ENTRIES],
        &[],
    )
}
