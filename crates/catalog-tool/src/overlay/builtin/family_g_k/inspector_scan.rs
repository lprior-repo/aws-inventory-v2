use super::policy;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    policy::finish_empty(
        "inspector-scan",
        DEFERRED,
        "ScanSbom performs billed vulnerability analysis on supplied software content; it does not enumerate inventory. No callable policy is approved.",
        &[(policy::DenyReason::Paid, PAID)],
    )
}

const DEFERRED: &[&str] = &[];

const PAID: &[&str] = ops![ScanSbom];
