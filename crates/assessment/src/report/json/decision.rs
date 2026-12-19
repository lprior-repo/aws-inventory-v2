#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
#[cfg(inventory_verus)]
use vstd::prelude::*;

macro_rules! json_codes {
    ($($item:item)*) => {
        $(
            #[cfg(inventory_verus)]
            verus! { $item }
            #[cfg(not(inventory_verus))]
            $item
        )*
    };
}

json_codes! {
pub(crate) const SUPPORTED_VERSION: u64 = 1;
pub(crate) const COVERAGE_EMPTY: u8 = 0;
pub(crate) const COVERAGE_REPORTED: u8 = 1;
}

#[cfg(inventory_verus)]
verus! {
    pub(crate) open spec fn schema_version_supported_spec(version: u64) -> bool {
        version == SUPPORTED_VERSION
    }

    pub(crate) open spec fn coverage_state_code_spec(section_count: usize) -> u8 {
        if section_count == 0 { COVERAGE_EMPTY } else { COVERAGE_REPORTED }
    }

    pub(crate) open spec fn decoder_root_consistent_spec(
        is_green: bool,
        section_count: usize,
        rejected: bool,
        unknown_state: bool,
        sections_green: bool,
    ) -> bool {
        (!is_green || (section_count > 0 && !rejected && !unknown_state))
            && (is_green == (!rejected && section_count > 0 && sections_green))
    }
}

#[cfg_attr(
    flux,
    flux::sig(fn(version: u64) -> bool[version == SUPPORTED_VERSION])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(supported => ensures supported == schema_version_supported_spec(version)))]
pub(crate) fn schema_version_supported(version: u64) -> bool {
    version == SUPPORTED_VERSION
}

#[cfg_attr(
    flux,
    flux::sig(fn(section_count: usize) -> u8[if section_count == 0 { COVERAGE_EMPTY } else { COVERAGE_REPORTED }])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(state => ensures state == coverage_state_code_spec(section_count)))]
pub(crate) fn coverage_state_code(section_count: usize) -> u8 {
    if section_count == 0 {
        COVERAGE_EMPTY
    } else {
        COVERAGE_REPORTED
    }
}

#[cfg_attr(
    flux,
    flux::sig(fn(is_green: bool, section_count: usize, rejected: bool, unknown_state: bool, sections_green: bool) -> bool[(!is_green || (section_count > 0 && !rejected && !unknown_state)) && (is_green == (!rejected && section_count > 0 && sections_green))])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(consistent => ensures consistent == decoder_root_consistent_spec(is_green, section_count, rejected, unknown_state, sections_green)))]
pub(crate) fn decoder_root_consistent(
    is_green: bool,
    section_count: usize,
    rejected: bool,
    unknown_state: bool,
    sections_green: bool,
) -> bool {
    (!is_green || (section_count > 0 && !rejected && !unknown_state))
        && (is_green == (!rejected && section_count > 0 && sections_green))
}

#[cfg(inventory_verus)]
verus! {
    pub(crate) fn production_decoder_guard(
        is_green: bool,
        section_count: usize,
        rejected: bool,
        unknown_state: bool,
        sections_green: bool,
    ) -> (consistent: bool)
        ensures consistent == decoder_root_consistent_spec(
            is_green,
            section_count,
            rejected,
            unknown_state,
            sections_green,
        ),
    {
        let consistent = decoder_root_consistent(
            is_green,
            section_count,
            rejected,
            unknown_state,
            sections_green,
        );
        proof {
            assert(consistent == decoder_root_consistent_spec(
                is_green,
                section_count,
                rejected,
                unknown_state,
                sections_green,
            ));
        }
        consistent
    }

    proof fn schema_accepts_exactly_the_supported_version(version: u64)
        ensures schema_version_supported_spec(version) == (version == SUPPORTED_VERSION),
    {
    }

    proof fn coverage_state_preserves_empty_and_reported_distinction(section_count: usize)
        ensures
            (coverage_state_code_spec(section_count) == COVERAGE_EMPTY) == (section_count == 0),
            (coverage_state_code_spec(section_count) == COVERAGE_REPORTED) == (section_count != 0),
    {
    }

    proof fn decoder_rejects_empty_green_claim(
        rejected: bool,
        unknown_state: bool,
        sections_green: bool,
    )
        ensures !decoder_root_consistent_spec(true, 0, rejected, unknown_state, sections_green),
    {
    }
}
