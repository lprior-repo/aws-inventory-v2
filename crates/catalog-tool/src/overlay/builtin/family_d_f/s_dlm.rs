use super::support::{inventory, key, queried, reviewed_with_model_deferrals, tagged};
use crate::overlay::{NameError, Paginator, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "dlm",
        vec![queried(
            tagged(
                inventory(
                    "GetLifecyclePolicies",
                    "Policies",
                    key(&["PolicyId"])?,
                    Paginator::None,
                )?,
                "Tags",
            )?,
            &["PolicyId", "State", "PolicyType"],
        )?],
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
