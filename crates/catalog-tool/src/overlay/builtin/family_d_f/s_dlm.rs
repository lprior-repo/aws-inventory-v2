use super::support::{inventory_rows, kkey, page, reviewed_with_model_deferrals};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "dlm",
        inventory_rows! {
            "GetLifecyclePolicies" => listed("Policies", kkey(&["PolicyId"]), page(),
                &["PolicyId", "State", "PolicyType"]).tags("Tags"),
        }?,
        &[super::s_dlm_decisions_0::ENTRIES],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
super::super::lowering::model_deferrals! { pub(super),
    CreateLifecyclePolicy, DeleteLifecyclePolicy, ListTagsForResource, TagResource, UntagResource,
    UpdateLifecyclePolicy,
}
