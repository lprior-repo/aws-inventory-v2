use super::policy;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let approved = vec![policy::regional_arn_query(
        "ListTunnels",
        "tunnelSummaries",
        "tunnelArn",
        Some(("nextToken", "nextToken")),
    )?];
    policy::finish(
        "iotsecuretunneling",
        approved,
        DEFERRED,
        "Tunnel summaries omit source/destination access tokens and are approved. DescribeTunnel and other detail/capability paths are not approved; tunnel lifecycle mutations are denied.",
        &[(policy::DenyReason::Mutating, MUTATING)],
    )
}

const DEFERRED: &[&str] = &["DescribeTunnel", "ListTagsForResource"];

const MUTATING: &[&str] = &[
    "CloseTunnel",
    "OpenTunnel",
    "RotateTunnelAccessToken",
    "TagResource",
    "UntagResource",
];
