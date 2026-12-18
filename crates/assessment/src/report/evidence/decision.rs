#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(inventory_verus)]
use verus_builtin_macros::verus;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceAvailability {
    Linked,
    Missing,
    Withheld,
}

#[cfg(inventory_verus)]
verus! {
    pub(crate) open spec fn evidence_not_missing_spec(availability_code: u8) -> bool {
        availability_code == 0 || availability_code == 2
    }

    pub(crate) open spec fn evidence_availability_spec(reference_present: bool) -> EvidenceAvailability {
        if reference_present {
            EvidenceAvailability::Linked
        } else {
            EvidenceAvailability::Missing
        }
    }

    pub(crate) open spec fn evidence_availability_code_spec(availability: EvidenceAvailability) -> u8 {
        match availability {
            EvidenceAvailability::Linked => 0,
            EvidenceAvailability::Missing => 1,
            EvidenceAvailability::Withheld => 2,
        }
    }

    pub(crate) open spec fn evidence_availability_has_evidence_spec(availability: EvidenceAvailability) -> bool {
        availability != EvidenceAvailability::Missing
    }
    pub(crate) open spec fn evidence_link_components_spec(
        reference: [u8; 32],
    ) -> ([u8; 32], [u8; 32]) {
        (reference, reference)
    }

    pub(crate) open spec fn evidence_link_components_if_present_spec(
        reference: Option<[u8; 32]>,
    ) -> (Option<[u8; 32]>, Option<[u8; 32]>) {
        match reference {
            Some(reference) => (Some(reference), Some(reference)),
            None => (None, None),
        }
    }

    pub(crate) open spec fn within_limit_spec(count: usize, limit: usize) -> bool {
        count <= limit
    }

    proof fn missing_code_is_not_success()
        ensures !evidence_not_missing_spec(1),
    {
    }

    proof fn withheld_code_is_not_verified_success()
        ensures evidence_not_missing_spec(2),
    {
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(availability: EvidenceAvailability[@value]) -> u8[
    if value == EvidenceAvailability::Linked { 0 }
    else if value == EvidenceAvailability::Missing { 1 }
    else { 2 }
]))]
#[cfg_attr(inventory_verus, verus_spec(code => ensures
    code == evidence_availability_code_spec(availability),
))]
pub(crate) const fn evidence_availability_code(availability: EvidenceAvailability) -> u8 {
    match availability {
        EvidenceAvailability::Linked => 0,
        EvidenceAvailability::Missing => 1,
        EvidenceAvailability::Withheld => 2,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(reference_present: bool) -> EvidenceAvailability[
    if reference_present { EvidenceAvailability::Linked }
    else { EvidenceAvailability::Missing }
]))]
#[cfg_attr(inventory_verus, verus_spec(availability => ensures
    availability == evidence_availability_spec(reference_present),
))]
pub(crate) fn evidence_availability(reference_present: bool) -> EvidenceAvailability {
    if reference_present {
        EvidenceAvailability::Linked
    } else {
        EvidenceAvailability::Missing
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(availability_code: u8) -> bool{present:
    present == (availability_code == 0 || availability_code == 2)
}))]
#[cfg_attr(inventory_verus, verus_spec(present => ensures
    present == evidence_not_missing_spec(availability_code),
))]
pub(crate) const fn evidence_not_missing(availability_code: u8) -> bool {
    availability_code == 0 || availability_code == 2
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(availability: EvidenceAvailability[@value]) -> bool[
    value != EvidenceAvailability::Missing
]))]
#[cfg_attr(inventory_verus, verus_spec(present => ensures
    present == evidence_availability_has_evidence_spec(availability),
))]
pub(crate) fn evidence_availability_has_evidence(availability: EvidenceAvailability) -> bool {
    evidence_not_missing(evidence_availability_code(availability))
}

#[cfg(inventory_verus)]
verus! {
    pub(crate) proof fn linked_availability_has_reference()
        ensures evidence_availability_spec(true) == EvidenceAvailability::Linked,
            evidence_availability_has_evidence_spec(evidence_availability_spec(true)),
    {
    }

    pub(crate) proof fn absent_availability_lacks_reference()
        ensures evidence_availability_spec(false) == EvidenceAvailability::Missing,
            !evidence_availability_has_evidence_spec(evidence_availability_spec(false)),
    {
    }

    pub(crate) proof fn withheld_availability_is_not_linked()
        ensures evidence_availability_has_evidence_spec(EvidenceAvailability::Withheld),
            EvidenceAvailability::Withheld != EvidenceAvailability::Linked,
    {
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(count: usize, limit: usize) -> bool[count <= limit]))]
#[cfg_attr(inventory_verus, verus_spec(within => ensures within == within_limit_spec(count, limit)))]
pub(crate) fn within_limit(count: usize, limit: usize) -> bool {
    count <= limit
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(anchor => ensures
    anchor == reference,
))]
pub(crate) fn evidence_anchor(reference: [u8; 32]) -> [u8; 32] {
    reference
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(label => ensures
    label == reference,
))]
pub(crate) fn evidence_label(reference: [u8; 32]) -> [u8; 32] {
    reference
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(components => ensures
    components == evidence_link_components_spec(reference),
))]
pub(crate) fn evidence_link_components(
    reference: [u8; 32],
) -> ([u8; 32], [u8; 32]) {
    (
        evidence_anchor(reference),
        evidence_label(reference),
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(components => ensures
    components == evidence_link_components_if_present_spec(reference),
))]
pub(crate) fn evidence_link_components_if_present(
    reference: Option<[u8; 32]>,
) -> (Option<[u8; 32]>, Option<[u8; 32]>) {
    match reference {
        Some(reference) => {
            let (anchor, label) = evidence_link_components(reference);
            (Some(anchor), Some(label))
        }
        None => (None, None),
    }
}

#[cfg(inventory_verus)]
verus! {
    pub(crate) proof fn report_count_bounds_match(count: usize, limit: usize)
        ensures within_limit_spec(count, limit) == (count <= limit),
    {
    }

    pub(crate) proof fn absent_reference_projects_no_anchor_or_label()
        ensures evidence_link_components_if_present_spec(None) == (None, None),
    {
    }

    pub(crate) proof fn present_reference_preserves_anchor_and_label(reference: [u8; 32])
        ensures evidence_link_components_if_present_spec(Some(reference))
            == (Some(reference), Some(reference)),
    {
    }
}