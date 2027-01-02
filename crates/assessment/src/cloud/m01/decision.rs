#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CloudProvider {
    Aws,
    Azure,
    Gcp,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(flux, flux::refined_by(code: int))]
pub enum ResourceCategory {
    #[cfg_attr(flux, flux::variant(ResourceCategory[1]))]
    Compute,
    #[cfg_attr(flux, flux::variant(ResourceCategory[2]))]
    Network,
    #[cfg_attr(flux, flux::variant(ResourceCategory[3]))]
    Storage,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloudKeyError {
    MissingProvider,
    UnknownProvider,
    Scope,
    Location,
    Kind,
    Id,
    TokenEmpty,
    TokenCycle,
    TokenTooLong,
    ScopeMismatch,
    RowShape,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(len: usize) -> bool{value: value == (len > 0 && len <= 4096)}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (len > 0 && len <= 4096)))]
#[must_use]
pub fn id_len_ok(len: usize) -> bool {
    len > 0 && len <= 4096
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == provider_result(raw),))]
pub fn decide_provider(raw: Option<&str>) -> Result<CloudProvider, CloudKeyError> {
    match raw {
        None => Err(CloudKeyError::MissingProvider),
        Some(value) if text_matches(value, "aws") => Ok(CloudProvider::Aws),
        Some(value) if text_matches(value, "azure") => Ok(CloudProvider::Azure),
        Some(value) if text_matches(value, "gcp") => Ok(CloudProvider::Gcp),
        Some(_) => Err(CloudKeyError::UnknownProvider),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match (expected, actual) {
        (CloudProvider::Aws, CloudProvider::Aws)
        | (CloudProvider::Azure, CloudProvider::Azure)
        | (CloudProvider::Gcp, CloudProvider::Gcp) => Ok(()),
        _ => Err(CloudKeyError::UnknownProvider),
    },
))]
pub fn admit_provider_pair(
    expected: CloudProvider,
    actual: CloudProvider,
) -> Result<(), CloudKeyError> {
    match (expected, actual) {
        (CloudProvider::Aws, CloudProvider::Aws)
        | (CloudProvider::Azure, CloudProvider::Azure)
        | (CloudProvider::Gcp, CloudProvider::Gcp) => Ok(()),
        _ => Err(CloudKeyError::UnknownProvider),
    }
}

impl std::str::FromStr for CloudProvider {
    type Err = CloudKeyError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        decide_provider(Some(value))
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (value@ == expected@)))]
fn text_matches(value: &str, expected: &str) -> bool {
    value == expected
}

impl CloudProvider {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Aws => "aws",
            Self::Azure => "azure",
            Self::Gcp => "gcp",
        }
    }
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn provider_result(raw: Option<&str>) -> Result<CloudProvider, CloudKeyError> {
        match raw {
            None => Err(CloudKeyError::MissingProvider),
            Some(value) => {
                if value@ == "aws"@ {
                    Ok(CloudProvider::Aws)
                } else if value@ == "azure"@ {
                    Ok(CloudProvider::Azure)
                } else if value@ == "gcp"@ {
                    Ok(CloudProvider::Gcp)
                } else {
                    Err(CloudKeyError::UnknownProvider)
                }
            }
        }
    }

    pub open spec fn account_id_valid(account: &str) -> bool {
        let bytes = account.spec_bytes();
        bytes.len() == 12 && (forall|i: int| 0 <= i < 12 ==> 48 <= #[trigger] bytes[i] <= 57)
    }

}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == account_id_valid(scope),))]
pub(super) fn aws_scope_valid(scope: &str) -> bool {
    let bytes = scope.as_bytes();
    if bytes.len() != 12 {
        return false;
    }
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= bytes.len(), bytes.len() == 12, bytes@ == scope.spec_bytes(),
            forall|i: int| 0 <= i < index ==> 48 <= #[trigger] bytes@[i] <= 57,
        decreases bytes.len() - index,
    ))]
    while index < bytes.len() {
        let Some(byte) = bytes.get(index) else {
            return false;
        };
        if *byte < b'0' || *byte > b'9' {
            return false;
        }
        index = index.saturating_add(1);
    }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(super) fn aws_location_valid(location: &str) -> bool {
    region_valid(location)
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(super) fn aws_kind_valid(kind: &str) -> bool {
    kind_valid(kind)
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(super) fn aws_partition_region_valid(partition: &str, region: &str) -> bool {
    text_matches(region, "global")
        || (partition_accepts_region(partition, region)
            && region_valid(region)
            && !starts_with_bytes(region, b"eu-isoe-")
            && !starts_with_bytes(region, b"eusc-"))
}

#[cfg_attr(inventory_verus, verus_verify)]
fn starts_with_bytes(value: &str, prefix: &[u8]) -> bool {
    let bytes = value.as_bytes();
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant index <= prefix.len(), bytes@ == value.spec_bytes(),
        decreases prefix.len() - index,
    ))]
    while index < prefix.len() {
        let Some(prefix_byte) = prefix.get(index) else {
            return false;
        };
        if bytes.get(index) != Some(prefix_byte) {
            return false;
        }
        index = index.saturating_add(1);
    }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
fn partition_accepts_region(partition: &str, region: &str) -> bool {
    if !partition_region_shape_valid(region) {
        return false;
    }
    match (
        text_matches(partition, "aws"),
        text_matches(partition, "aws-cn"),
        text_matches(partition, "aws-us-gov"),
    ) {
        (true, _, _) => {
            !starts_with_bytes(region, b"cn-")
                && !starts_with_bytes(region, b"us-gov-")
                && !starts_with_bytes(region, b"us-iso")
                && !starts_with_bytes(region, b"eu-isoe-")
                && !starts_with_bytes(region, b"eusc-")
        }
        (_, true, _) => starts_with_bytes(region, b"cn-"),
        (_, _, true) => starts_with_bytes(region, b"us-gov-"),
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
fn partition_shape_byte(byte: u8, previous_hyphen: &mut bool, segments: &mut u8) -> bool {
    match byte {
        b'-' => {
            if *previous_hyphen {
                return false;
            }
            *segments = segments.saturating_add(1);
            *previous_hyphen = true;
            true
        }
        b'a'..=b'z' | b'0'..=b'9' => {
            *previous_hyphen = false;
            true
        }
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
fn partition_region_shape_valid(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.is_empty() || bytes.len() > 64 {
        return false;
    }
    let mut segments = 1_u8;
    let mut previous_hyphen = true;
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant index <= bytes.len(), bytes@ == value.spec_bytes(), segments >= 1,
        decreases bytes.len() - index,
    ))]
    while index < bytes.len() {
        let Some(byte) = bytes.get(index) else {
            return false;
        };
        if !partition_shape_byte(*byte, &mut previous_hyphen, &mut segments) {
            return false;
        }
        index = index.saturating_add(1);
    }
    segments >= 3 && !previous_hyphen
}

#[cfg_attr(inventory_verus, verus_verify)]
fn region_valid(value: &str) -> bool {
    text_matches(value, "global") || (value.len() <= 64 && regional_region_valid(value))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy)]
enum RegionPart {
    Start,
    Letter,
    Separator,
    InternalHyphens,
    Number,
}

#[cfg_attr(inventory_verus, verus_verify)]
fn advance_region_part(part: RegionPart, byte: u8) -> Option<RegionPart> {
    match (part, byte) {
        (RegionPart::Separator | RegionPart::Number, b'0'..=b'9') => Some(RegionPart::Number),
        (RegionPart::Number, _) => None,
        (_, b'a'..=b'z') => Some(RegionPart::Letter),
        (RegionPart::Letter, b'-') => Some(RegionPart::Separator),
        (RegionPart::Separator | RegionPart::InternalHyphens, b'-') => {
            Some(RegionPart::InternalHyphens)
        }
        _ => None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
fn regional_region_valid(value: &str) -> bool {
    let bytes = value.as_bytes();
    let mut part = RegionPart::Start;
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant index <= bytes.len(), bytes@ == value.spec_bytes(),
        decreases bytes.len() - index,
    ))]
    while index < bytes.len() {
        let Some(byte) = bytes.get(index) else {
            return false;
        };
        let Some(next_part) = advance_region_part(part, *byte) else {
            return false;
        };
        part = next_part;
        index = index.saturating_add(1);
    }
    matches!(part, RegionPart::Number)
}

#[cfg_attr(inventory_verus, verus_verify)]
fn advance_kind(
    bytes: &[u8],
    index: usize,
    separators: &mut u8,
    populated: &mut bool,
) -> Option<usize> {
    let byte = *bytes.get(index)?;
    match byte {
        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' => {
            *populated = true;
            return index.checked_add(1);
        }
        b':' => {
            if !*populated || *separators >= 2 {
                return None;
            }
        }
        _ => return None,
    }
    if bytes.get(index.checked_add(1)?) != Some(&b':') {
        return None;
    }
    *separators = separators.saturating_add(1);
    *populated = false;
    index.checked_add(2)
}

#[cfg_attr(inventory_verus, verus_verify)]
fn kind_valid(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() > 256 {
        return false;
    }
    let mut index = 0_usize;
    let mut separators = 0_u8;
    let mut populated = false;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant index <= bytes.len(), bytes@ == value.spec_bytes(), separators <= 2,
        decreases bytes.len() - index,
    ))]
    while index < bytes.len() {
        let Some(next) = advance_kind(bytes, index, &mut separators, &mut populated) else {
            return false;
        };
        index = next;
    }
    populated && separators == 2
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(super) fn azure_scope_valid(scope: &str) -> bool {
    let bytes = scope.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant index <= bytes.len(), bytes@ == scope.spec_bytes(),
        decreases bytes.len() - index,
    ))]
    while index < bytes.len() {
        let Some(byte) = bytes.get(index) else {
            return false;
        };
        let valid = if index == 8 || index == 13 || index == 18 || index == 23 {
            *byte == b'-'
        } else {
            (*byte >= b'0' && *byte <= b'9') || (*byte >= b'a' && *byte <= b'f')
        };
        if !valid {
            return false;
        }
        index = index.saturating_add(1);
    }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(super) fn azure_location_valid(location: &str) -> bool {
    if text_matches(location, "global") {
        return true;
    }
    let bytes = location.as_bytes();
    if bytes.is_empty() || bytes.len() > 32 {
        return false;
    }
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant index <= bytes.len(), bytes@ == location.spec_bytes(),
        decreases bytes.len() - index,
    ))]
    while index < bytes.len() {
        let Some(byte) = bytes.get(index) else {
            return false;
        };
        if !((*byte >= b'a' && *byte <= b'z') || (*byte >= b'0' && *byte <= b'9')) {
            return false;
        }
        index = index.saturating_add(1);
    }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
fn azure_kind_byte(byte: u8, separator: &mut Option<usize>, index: usize) -> bool {
    match byte {
        b'/' => {
            if separator.is_some() {
                return false;
            }
            *separator = Some(index);
            true
        }
        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' => true,
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(super) fn azure_kind_valid(kind: &str) -> bool {
    let bytes = kind.as_bytes();
    let mut separator = None;
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant index <= bytes.len(), bytes@ == kind.spec_bytes(),
        decreases bytes.len() - index,
    ))]
    while index < bytes.len() {
        let Some(byte) = bytes.get(index) else {
            return false;
        };
        if !azure_kind_byte(*byte, &mut separator, index) {
            return false;
        }
        let Some(next) = index.checked_add(1) else {
            return false;
        };
        index = next;
    }
    let Some(present_separator) = separator else {
        return false;
    };
    present_separator > 0 && present_separator < bytes.len().saturating_sub(1)
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(super) fn gcp_scope_valid(scope: &str) -> bool {
    aws_scope_valid(scope)
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(super) fn gcp_location_valid(location: &str) -> bool {
    if text_matches(location, "global") {
        return true;
    }
    let bytes = location.as_bytes();
    if bytes.is_empty() || bytes.len() > 32 {
        return false;
    }
    let Some(first) = bytes.first() else {
        return false;
    };
    if *first < b'a' || *first > b'z' {
        return false;
    }
    let mut index = 1_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant 1 <= index <= bytes.len(), bytes@ == location.spec_bytes(),
        decreases bytes.len() - index,
    ))]
    while index < bytes.len() {
        let Some(byte) = bytes.get(index) else {
            return false;
        };
        if !((*byte >= b'a' && *byte <= b'z') || (*byte >= b'0' && *byte <= b'9') || *byte == b'-')
        {
            return false;
        }
        index = index.saturating_add(1);
    }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
struct GcpKindState {
    separator: Option<usize>,
    has_service_dot: bool,
    service_populated: bool,
    name_populated: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
fn advance_gcp_service(state: &mut GcpKindState, byte: u8) -> bool {
    match byte {
        b'.' => state.has_service_dot = true,
        b'a'..=b'z' | b'0'..=b'9' | b'-' => {}
        _ => return false,
    }
    state.service_populated = true;
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
fn advance_gcp_kind(state: &mut GcpKindState, byte: u8, index: usize) -> bool {
    if byte == b'/' {
        if state.separator.is_some() || !state.service_populated {
            return false;
        }
        state.separator = Some(index);
        return true;
    }
    if state.separator.is_none() {
        return advance_gcp_service(state, byte);
    }
    match byte {
        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' => {
            state.name_populated = true;
            true
        }
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(super) fn gcp_kind_valid(kind: &str) -> bool {
    let bytes = kind.as_bytes();
    let mut state = GcpKindState {
        separator: None,
        has_service_dot: false,
        service_populated: false,
        name_populated: false,
    };
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant index <= bytes.len(), bytes@ == kind.spec_bytes(),
        decreases bytes.len() - index,
    ))]
    while index < bytes.len() {
        let Some(byte) = bytes.get(index) else {
            return false;
        };
        if !advance_gcp_kind(&mut state, *byte, index) {
            return false;
        }
        index = index.saturating_add(1);
    }
    state.separator.is_some()
        && state.has_service_dot
        && state.service_populated
        && state.name_populated
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(super) fn id_valid(id: &str) -> bool {
    let bytes = id.as_bytes();
    if !id_len_ok(bytes.len()) {
        return false;
    }
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant index <= bytes.len(), bytes@ == id.spec_bytes(),
        decreases bytes.len() - index,
    ))]
    while index < bytes.len() {
        let Some(byte) = bytes.get(index) else {
            return false;
        };
        if *byte < 0x20 || *byte == 0x7f {
            return false;
        }
        if *byte == 0xc2
            && matches!(bytes.get(index.saturating_add(1)), Some(next) if *next >= 0x80 && *next <= 0x9f)
        {
            return false;
        }
        index = index.saturating_add(1);
    }
    true
}

#[cfg(kani)]
mod proofs {
    use super::{CloudKeyError, CloudProvider, decide_provider, id_len_ok};

    #[kani::proof]
    #[kani::unwind(1)]
    fn cloud_key_preimage_provider_distinct() {
        let selector: u8 = kani::any();
        kani::assume(selector <= 3);
        let provider = match selector {
            0 => decide_provider(None),
            1 => decide_provider(Some("aws")),
            2 => decide_provider(Some("azure")),
            _ => decide_provider(Some("gcp")),
        };
        match (selector, provider) {
            (0, Err(CloudKeyError::MissingProvider)) => {
                kani::cover!(true, "missing provider is rejected");
            }
            (1, Ok(CloudProvider::Aws)) => kani::cover!(true, "AWS provider accepted"),
            (2, Ok(CloudProvider::Azure)) => kani::cover!(true, "Azure provider accepted"),
            (3, Ok(CloudProvider::Gcp)) => kani::cover!(true, "GCP provider accepted"),
            _ => assert!(false),
        }
    }

    #[kani::proof]
    #[kani::unwind(1)]
    fn cloud_id_len_bound() {
        let len: usize = kani::any();
        kani::assume((4095..=4098).contains(&len));
        assert_eq!(id_len_ok(len), len > 0 && len <= 4096);
        if len == 4096 {
            kani::cover!(id_len_ok(len), "id maximum boundary accepted");
        }
        if len == 4097 {
            kani::cover!(!id_len_ok(len), "adjacent id length rejected");
        }
    }
}
