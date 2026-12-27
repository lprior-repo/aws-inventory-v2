use super::support::{entries, karn, op, reviewed, tok};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "dsql",
        entries(&[
            op("ListClusters", "clusters", karn("arn"), tok("nextToken"))
                .query(&["arn", "identifier"]),
            op("ListStreams", "streams", karn("arn"), tok("nextToken"))
                .bind(&[("clusterIdentifier", "ListClusters", "identifier")])
                .query(&["arn", "clusterIdentifier", "streamIdentifier"]),
        ])?,
        &[super::s_dsql_decisions_0::ENTRIES],
        &[],
    )
}
