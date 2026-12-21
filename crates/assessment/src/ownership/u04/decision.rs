#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceClass {
    VerifiedMapping,
    VerifiedStack,
    Tag,
    Author,
    Missing,
}

impl EvidenceClass {
    pub const fn rank(self) -> u8 {
        match self {
            Self::VerifiedMapping => 0,
            Self::VerifiedStack => 1,
            Self::Tag => 2,
            Self::Author => 3,
            Self::Missing => 4,
        }
    }
}

/// Return true only when verified provenance authorizes repository assignment.
/// Tag and author claims are retained as context but cannot authorize it.
#[cfg_attr(flux, flux::sig(fn(mapping_verified: bool, stack_verified: bool, tag: bool, author: bool) -> u8{v: v <= 4}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if mapping_verified { 0u8 } else if stack_verified { 1u8 }
        else if tag { 2u8 } else if author { 3u8 } else { 4u8 },
))]
pub(crate) fn evidence_class(
    mapping_verified: bool,
    stack_verified: bool,
    tag: bool,
    author: bool,
) -> u8 {
    if mapping_verified { EvidenceClass::VerifiedMapping.rank() }
    else if stack_verified { EvidenceClass::VerifiedStack.rank() }
    else if tag { EvidenceClass::Tag.rank() }
    else if author { EvidenceClass::Author.rank() }
    else { EvidenceClass::Missing.rank() }
}

/// Adapt the production mapping-verification predicate without duplicating it.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == crate::ownership::app::mapping_authorized(valid, same_mapping, verified),
))]
pub(crate) fn trusted_mapping(valid: bool, same_mapping: bool, verified: bool) -> bool {
    crate::ownership::app::mapping_authorized(valid, same_mapping, verified)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(assigned => ensures assigned == (class <= 1),))]
pub(crate) fn assignment_admitted(class: u8) -> bool {
    class <= 1
}
