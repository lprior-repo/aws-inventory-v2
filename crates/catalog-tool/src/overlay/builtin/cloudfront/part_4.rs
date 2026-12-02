use super::super::lowering::deferred;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListInvalidationsForDistributionTenant",
            deferred(
                "Can obtain tenant Id from ListDistributionTenants, but InvalidationList.Items omit that tenant Id. Need request-context composite identity to distinguish invalidations scoped to different tenants.",
            ),
        ),
        (
            "ListTagsForResource",
            deferred(
                "Requires Resource ARN across heterogeneous eligible CloudFront kinds. Tags output omits the resource ARN; need multi-source bindings and request-context identity/tag attachment, not independent tag resources.",
            ),
        ),
    ])
}
