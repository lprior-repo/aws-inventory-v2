#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct PreviewFindingInputs {
        pub deployed: bool,
        pub preview: bool,
        pub complete: bool,
        pub ownership: bool,
        pub owner_present: bool,
        pub references: bool,
        pub expires_at_ms: i64,
        pub now_ms: i64,
        pub retain: bool,
        pub legal_hold: bool,
    }

    pub open spec fn expiry_boundary_spec(now_ms: i64, expires_at_ms: i64) -> bool {
        now_ms >= 0 && expires_at_ms >= 0
            && (now_ms as int) >= (expires_at_ms as int) + 86_400_000
    }

    pub open spec fn preview_stack_finding_spec(inputs: PreviewFindingInputs) -> bool {
        inputs.deployed && inputs.preview && inputs.complete && inputs.ownership
            && inputs.owner_present && inputs.references
            && expiry_boundary_spec(inputs.now_ms, inputs.expires_at_ms)
            && !inputs.retain && !inputs.legal_hold
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreviewFindingInputs {
    pub deployed: bool,
    pub preview: bool,
    pub complete: bool,
    pub ownership: bool,
    pub owner_present: bool,
    pub references: bool,
    pub expires_at_ms: i64,
    pub now_ms: i64,
    pub retain: bool,
    pub legal_hold: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(expiry_boundary_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == expiry_boundary_spec(now_ms, expires_at_ms)))]
fn meets_expiry_threshold(now_ms: i64, expires_at_ms: i64) -> bool {
    #[cfg(inventory_verus)]
    {
        now_ms >= 0
            && expires_at_ms >= 0
            && now_ms >= expires_at_ms
            && match now_ms.checked_sub(expires_at_ms) {
                Some(elapsed) => elapsed >= 86_400_000,
                None => false,
            }
    }
    #[cfg(not(inventory_verus))]
    {
        super::flux_core::valid_timestamps(now_ms, expires_at_ms)
            && super::flux_core::is_past_expiry(now_ms, expires_at_ms)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(preview_stack_finding_spec)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == preview_stack_finding_spec(inputs)))]
pub fn preview_stack_finding(inputs: PreviewFindingInputs) -> bool {
    inputs.deployed
        && inputs.preview
        && inputs.complete
        && inputs.ownership
        && inputs.owner_present
        && inputs.references
        && meets_expiry_threshold(inputs.now_ms, inputs.expires_at_ms)
        && !inputs.retain
        && !inputs.legal_hold
}
