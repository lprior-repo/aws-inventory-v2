#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum SourceCoverage {
        Complete,
        Partial,
        Failed,
        Unobserved,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum DeclarationMatch {
        Exact,
        Ambiguous,
        Unverified,
        None,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Adoption {
        Adopted,
        Unmanaged,
        Unknown,
    }

    pub open spec fn classify_source_spec(
        coverage: SourceCoverage,
        declaration_match: DeclarationMatch,
    ) -> Adoption {
        if coverage == SourceCoverage::Complete && declaration_match == DeclarationMatch::Exact {
            Adoption::Adopted
        } else if coverage == SourceCoverage::Complete
            && declaration_match == DeclarationMatch::None
        {
            Adoption::Unmanaged
        } else {
            Adoption::Unknown
        }
    }

    pub open spec fn reduce_declaration_flags_spec(
        exact: bool,
        ambiguous: bool,
        unverified: bool,
    ) -> DeclarationMatch {
        if ambiguous {
            DeclarationMatch::Ambiguous
        } else if unverified {
            DeclarationMatch::Unverified
        } else if exact {
            DeclarationMatch::Exact
        } else {
            DeclarationMatch::None
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceCoverage {
    Complete,
    Partial,
    Failed,
    Unobserved,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeclarationMatch {
    Exact,
    Ambiguous,
    Unverified,
    None,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Adoption {
    Adopted,
    Unmanaged,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures
        (result == Adoption::Adopted) == (coverage == SourceCoverage::Complete
            && declaration_match == DeclarationMatch::Exact),
        (result == Adoption::Unmanaged) == (coverage == SourceCoverage::Complete
            && declaration_match == DeclarationMatch::None),
    )
)]
#[must_use]
pub fn classify_source(coverage: SourceCoverage, declaration_match: DeclarationMatch) -> Adoption {
    match (coverage, declaration_match) {
        (SourceCoverage::Complete, DeclarationMatch::Exact) => Adoption::Adopted,
        (SourceCoverage::Complete, DeclarationMatch::None) => Adoption::Unmanaged,
        _ => Adoption::Unknown,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures result == reduce_declaration_flags_spec(exact, ambiguous, unverified))
)]
pub fn reduce_declaration_flags(
    exact: bool,
    ambiguous: bool,
    unverified: bool,
) -> DeclarationMatch {
    match (ambiguous, unverified, exact) {
        (true, ..) => DeclarationMatch::Ambiguous,
        (false, true, ..) => DeclarationMatch::Unverified,
        (false, false, true) => DeclarationMatch::Exact,
        (false, false, false) => DeclarationMatch::None,
    }
}
