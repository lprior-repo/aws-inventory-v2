#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(rank: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceClass {
    #[cfg_attr(flux, flux::variant(EvidenceClass[0]))]
    VerifiedMapping,
    #[cfg_attr(flux, flux::variant(EvidenceClass[1]))]
    VerifiedStack,
    #[cfg_attr(flux, flux::variant(EvidenceClass[2]))]
    Tag,
    #[cfg_attr(flux, flux::variant(EvidenceClass[3]))]
    Author,
    #[cfg_attr(flux, flux::variant(EvidenceClass[4]))]
    Missing,
}

impl EvidenceClass {
    #[cfg(inventory_verus)]
    verus! {
        pub open spec fn evidence_class_rank_spec(class: EvidenceClass) -> u8 {
            match class {
                EvidenceClass::VerifiedMapping => 0,
                EvidenceClass::VerifiedStack => 1,
                EvidenceClass::Tag => 2,
                EvidenceClass::Author => 3,
                EvidenceClass::Missing => 4,
            }
        }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verifier::when_used_as_spec(evidence_class_rank_spec))]
    #[cfg_attr(flux, flux::sig(fn(self: EvidenceClass[@rank]) -> u8[rank]))]
    #[cfg_attr(
        inventory_verus,
        verus_spec(rank => ensures
            (rank == 0) == (self is VerifiedMapping),
            (rank == 1) == (self is VerifiedStack),
            (rank == 2) == (self is Tag),
            (rank == 3) == (self is Author),
            (rank == 4) == (self is Missing),
        )
    )]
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

// Return true only when verified provenance authorizes repository assignment.
// Tag and author claims are retained as context but cannot authorize it.
#[cfg(inventory_verus)]
verus! {
    pub open spec fn evidence_class_spec(
        mapping_verified: bool,
        stack_verified: bool,
        tag: bool,
        author: bool,
    ) -> EvidenceClass {
        match (mapping_verified, stack_verified, tag, author) {
            (true, _, _, _) => EvidenceClass::VerifiedMapping,
            (false, true, _, _) => EvidenceClass::VerifiedStack,
            (false, false, true, _) => EvidenceClass::Tag,
            (false, false, false, true) => EvidenceClass::Author,
            (false, false, false, false) => EvidenceClass::Missing,
        }
    }

    pub open spec fn assignment_admitted_spec(class: EvidenceClass) -> bool {
        EvidenceClass::evidence_class_rank_spec(class)
            <= EvidenceClass::evidence_class_rank_spec(EvidenceClass::VerifiedStack)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(evidence_class_spec))]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures
        result == evidence_class_spec(mapping_verified, stack_verified, tag, author),
    )
)]
pub(crate) fn evidence_class(
    mapping_verified: bool,
    stack_verified: bool,
    tag: bool,
    author: bool,
) -> EvidenceClass {
    match (mapping_verified, stack_verified, tag, author) {
        (true, _, _, _) => EvidenceClass::VerifiedMapping,
        (false, true, _, _) => EvidenceClass::VerifiedStack,
        (false, false, true, _) => EvidenceClass::Tag,
        (false, false, false, true) => EvidenceClass::Author,
        (false, false, false, false) => EvidenceClass::Missing,
    }
}

// Adapt the production mapping-verification predicate without duplicating it.
#[cfg(inventory_verus)]
verus! {
    pub open spec fn trusted_mapping_spec(
        valid: bool,
        same_mapping: bool,
        verified: bool,
    ) -> bool {
        crate::ownership::app::mapping_authorized_spec(valid, same_mapping, verified)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(trusted_mapping_spec))]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures
        result == trusted_mapping_spec(valid, same_mapping, verified),
    )
)]
pub(crate) fn trusted_mapping(valid: bool, same_mapping: bool, verified: bool) -> bool {
    crate::ownership::app::mapping_authorized(valid, same_mapping, verified)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(class: EvidenceClass[@class_rank]) -> bool[class_rank <= 1]),
)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(assignment_admitted_spec))]
#[cfg_attr(
    inventory_verus,
    verus_spec(assigned => ensures
        assigned == assignment_admitted_spec(class),
    )
)]
pub(crate) fn assignment_admitted(class: EvidenceClass) -> bool {
    class.rank() <= EvidenceClass::VerifiedStack.rank()
}
