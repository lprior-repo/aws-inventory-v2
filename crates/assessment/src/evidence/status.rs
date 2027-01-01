#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::reflect)]
pub enum SectionStatus {
    Unknown,
    Complete,
    Partial,
    Unavailable,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn section_is_complete(status: SectionStatus) -> bool {
        status == SectionStatus::Complete
    }

    pub open spec fn section_is_unavailable(status: SectionStatus) -> bool {
        status == SectionStatus::Unavailable
    }
}

#[cfg_attr(flux, flux::sig(fn(status: SectionStatus) -> bool[status == SectionStatus::Complete]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(value => ensures value == section_is_complete(status)))]
#[must_use]
pub fn section_is_complete_runtime(status: SectionStatus) -> bool {
    matches!(status, SectionStatus::Complete)
}

#[cfg_attr(flux, flux::sig(fn(status: SectionStatus) -> bool[status == SectionStatus::Unavailable]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(value => ensures value == section_is_unavailable(status)))]
#[must_use]
pub fn section_is_unavailable_runtime(status: SectionStatus) -> bool {
    matches!(status, SectionStatus::Unavailable)
}
