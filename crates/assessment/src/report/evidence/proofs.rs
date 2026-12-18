#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(inventory_verus)]
use verus_builtin_macros::verus;

#[cfg(inventory_verus)]
verus! {
    proof fn report_present_reference_identity(reference: [u8; 32])
        ensures super::decision::evidence_link_components_spec(reference)
            == (reference, reference),
    {
    }

    proof fn report_absent_reference_is_not_linked()
        ensures super::decision::evidence_link_components_if_present_spec(None)
            == (None, None),
    {
    }

    proof fn report_present_option_preserves_both_components(reference: [u8; 32])
        ensures super::decision::evidence_link_components_if_present_spec(Some(reference))
            == (Some(reference), Some(reference)),
    {
    }
}
