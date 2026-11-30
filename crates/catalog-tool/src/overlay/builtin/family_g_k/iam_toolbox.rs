use super::policy;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let approved = vec![];
    policy::finish(
        "iam-toolbox",
        approved,
        DEFERRED,
        "GetRequestAuthorizationDetails requires caller-provided authorizationId with no callable parent; requestContext, evaluations and policies describe a caller-specific authorization analysis, not account-owned resource inventory, and may contain sensitive policy/context data.",
            &[],
    )
}

const DEFERRED: &[&str] = &[
    "GetRequestAuthorizationDetails",
    "GetRequestAuthorizationPolicy",
];
