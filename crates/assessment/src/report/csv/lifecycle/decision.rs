#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub const MAX_LIFECYCLE_STATE_BYTES: usize = 128;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum LifecycleCoverage {
        Complete,
        Partial,
        Unknown,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum LifecycleCoverageAssertion {
        Complete,
        Partial,
        Unknown,
    }

    pub open spec fn state_text_spec(value: Option<&str>) -> Seq<char> {
        match value {
            Some(state) => state@,
            None => ""@,
        }
    }

    pub open spec fn identity_matches_spec(
        account_matches: bool,
        region_matches: bool,
        kind_matches: bool,
        id_matches: bool,
    ) -> bool {
        account_matches && region_matches && kind_matches && id_matches
    }

    pub open spec fn coverage_text_spec(coverage: LifecycleCoverage) -> Seq<char> {
        match coverage {
            LifecycleCoverage::Complete => "complete"@,
            LifecycleCoverage::Partial => "partial"@,
            LifecycleCoverage::Unknown => "unknown"@,
        }
    }
}

#[cfg(not(inventory_verus))]
pub const MAX_LIFECYCLE_STATE_BYTES: usize = 128;

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LifecycleCoverage {
    Complete,
    Partial,
    Unknown,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LifecycleCoverageAssertion {
    Complete,
    Partial,
    Unknown,
}

#[cfg_attr(
    flux,
    flux::sig(fn(length: usize) -> bool[0 < length && length <= MAX_LIFECYCLE_STATE_BYTES])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(valid => ensures
        valid == (0 < length && length <= MAX_LIFECYCLE_STATE_BYTES),
    )
)]
pub(crate) fn state_length_is_valid(length: usize) -> bool {
    0 < length && length <= MAX_LIFECYCLE_STATE_BYTES
}

#[cfg_attr(flux, flux::sig(fn(value: Option<&str>) -> &str))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures
        result@ == state_text_spec(value),
    )
)]
pub(crate) fn state_text(value: Option<&str>) -> &str {
    value.unwrap_or_default()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(
    has_observation: bool,
    supplied: LifecycleCoverageAssertion,
    complete_evidence: bool,
) -> LifecycleCoverage))]
#[cfg_attr(
    inventory_verus,
    verus_spec(coverage => ensures
        coverage == if !has_observation {
            LifecycleCoverage::Unknown
        } else if complete_evidence && supplied == LifecycleCoverageAssertion::Complete {
            LifecycleCoverage::Complete
        } else if supplied == LifecycleCoverageAssertion::Unknown {
            LifecycleCoverage::Unknown
        } else {
            LifecycleCoverage::Partial
        },
        !has_observation ==> coverage_text_spec(coverage) == "unknown"@,
    )
)]
pub fn projected_coverage(
    has_observation: bool,
    supplied: LifecycleCoverageAssertion,
    complete_evidence: bool,
) -> LifecycleCoverage {
    if !has_observation {
        return LifecycleCoverage::Unknown;
    }
    match (supplied, complete_evidence) {
        (LifecycleCoverageAssertion::Unknown, _) => LifecycleCoverage::Unknown,
        (LifecycleCoverageAssertion::Complete, true) => LifecycleCoverage::Complete,
        (LifecycleCoverageAssertion::Complete, false)
        | (LifecycleCoverageAssertion::Partial, _) => LifecycleCoverage::Partial,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(text => ensures text@ == coverage_text_spec(coverage))
)]
pub(crate) fn coverage_text(coverage: LifecycleCoverage) -> &'static str {
    match coverage {
        LifecycleCoverage::Complete => "complete",
        LifecycleCoverage::Partial => "partial",
        LifecycleCoverage::Unknown => "unknown",
    }
}

#[cfg_attr(
    flux,
    flux::sig(fn(
        account_matches: bool,
        region_matches: bool,
        kind_matches: bool,
        id_matches: bool,
    ) -> bool[account_matches && region_matches && kind_matches && id_matches])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures
        result == identity_matches_spec(account_matches, region_matches, kind_matches, id_matches),
    )
)]
pub(crate) fn identity_matches(
    account_matches: bool,
    region_matches: bool,
    kind_matches: bool,
    id_matches: bool,
) -> bool {
    account_matches && region_matches && kind_matches && id_matches
}

#[cfg(inventory_verus)]
verus! {
    proof fn lifecycle_identity_requires_every_resource_component(
        account_matches: bool,
        region_matches: bool,
        kind_matches: bool,
        id_matches: bool,
    )
        ensures identity_matches_spec(account_matches, region_matches, kind_matches, id_matches)
            == (account_matches && region_matches && kind_matches && id_matches),
    {
    }
}
