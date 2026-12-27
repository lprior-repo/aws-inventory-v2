use super::support::{entries, kkey, op, page, reviewed_with_model_deferrals};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "dlm",
        entries(&[op(
            "GetLifecyclePolicies",
            "Policies",
            kkey(&["PolicyId"]),
            page(),
        )
        .tags("Tags")
        .query(&["PolicyId", "State", "PolicyType"])])?,
        &[super::s_dlm_decisions_0::ENTRIES],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "CreateLifecyclePolicy",
    "DeleteLifecyclePolicy",
    "ListTagsForResource",
    "TagResource",
    "UntagResource",
    "UpdateLifecyclePolicy",
];
