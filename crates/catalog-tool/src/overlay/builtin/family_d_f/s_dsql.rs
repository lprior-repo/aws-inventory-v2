use super::support::{arn_paged, bound, queried, reviewed};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "dsql",
        vec![
            queried(
                arn_paged("ListClusters", "clusters", "arn", "nextToken")?,
                &["arn", "identifier"],
            )?,
            queried(
                bound(
                    arn_paged("ListStreams", "streams", "arn", "nextToken")?,
                    &[("clusterIdentifier", "ListClusters", "identifier")],
                )?,
                &["arn", "clusterIdentifier", "streamIdentifier"],
            )?,
        ],
        &[super::s_dsql_decisions_0::ENTRIES],
        &[],
    )
}
