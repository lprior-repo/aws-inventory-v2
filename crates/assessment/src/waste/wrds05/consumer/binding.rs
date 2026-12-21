#[cfg(inventory_verus)]
use vstd::prelude::*;

/// Shared identity gate used by the production savings consumer and its Verus
/// driver. Both the deployed resource and selected observation reference must
/// match before caller-provided measurements can be classified.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == (expected_resource_digest == supplied_resource_digest
        && expected_evidence_reference == supplied_evidence_reference),
))]
pub fn evidence_binding_matches(
    expected_resource_digest: [u8; 32],
    supplied_resource_digest: [u8; 32],
    expected_evidence_reference: [u8; 32],
    supplied_evidence_reference: [u8; 32],
) -> bool {
    expected_resource_digest == supplied_resource_digest
        && expected_evidence_reference == supplied_evidence_reference
}
