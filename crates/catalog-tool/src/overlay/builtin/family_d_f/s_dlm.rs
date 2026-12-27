use super::support::{Review, inventory_rows, kkey, page};

service_policy! {
    "dlm", inventory_rows! {
        "GetLifecyclePolicies" => listed("Policies", kkey(&["PolicyId"]), page(),
            &["PolicyId", "State", "PolicyType"]).tags("Tags"),
    }?;
    defer {
        GetLifecyclePolicy => Review::Custom("Policy singleton enrichment shares identity with summary enumeration; no merge/enrichment policy is registered. Summary resource inventory remains callable.", "Gets detailed information about the specified lifecycle policy."),
    }
    model: MODEL_DEFERRALS;
}

super::super::lowering::model_deferrals! { pub(super),
    CreateLifecyclePolicy, DeleteLifecyclePolicy, ListTagsForResource, TagResource, UntagResource,
    UpdateLifecyclePolicy,
}
