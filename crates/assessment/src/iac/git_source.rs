#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "git_source/decision.rs"]
mod decision;

#[cfg(kani)]
#[path = "git_source/proofs.rs"]
mod proofs;

pub use decision::{SourceKey, SourceKind, SourceProvenance, parse_source_provenance};
#[cfg(inventory_verus)]
pub use decision::{
    empty_path_is_rejected, empty_repository_is_rejected, input_error, path_is_admitted,
    repository_is_admitted, revision_admission_has_exact_width, revision_is_admitted,
    revision_wrong_width_is_rejected,
};

#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_REPOSITORY_BYTES: usize = 4096;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_ARTIFACT_PATH_BYTES: usize = 4096;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProvenanceError {
    IncompleteRepository,
    InvalidRepository,
    IncompleteRevision,
    InvalidRevision,
    InvalidArtifactPath,
}

impl core::fmt::Display for ProvenanceError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(match self {
            Self::IncompleteRepository => "repository identity is empty",
            Self::InvalidRepository => {
                "repository identity is not a credential-free https or ssh location"
            }
            Self::IncompleteRevision => "revision is empty",
            Self::InvalidRevision => {
                "revision must be a non-null lowercase 40- or 64-digit hexadecimal object id"
            }
            Self::InvalidArtifactPath => "artifact path is not a clean relative path",
        })
    }
}

impl core::error::Error for ProvenanceError {}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == decision::validation_result(decision::repository_error(repository@)),
))]
fn validate_repository_bytes(repository: &[u8]) -> Result<(), ProvenanceError> {
    if repository.is_empty() {
        return Err(ProvenanceError::IncompleteRepository);
    }
    if !decision::byte_length_admitted(repository.len(), MAX_REPOSITORY_BYTES) {
        return Err(ProvenanceError::InvalidRepository);
    }
    if repository_ok(repository) {
        Ok(())
    } else {
        Err(ProvenanceError::InvalidRepository)
    }
}

#[cfg(kani)]
fn validate_repository(repository: &str) -> Result<(), ProvenanceError> {
    validate_repository_bytes(repository.as_bytes())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if index < bytes@.len() { Some(bytes@[index as int]) } else { None },
))]
fn byte_at(bytes: &[u8], index: usize) -> Option<u8> {
    bytes.get(index).copied()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == decision::scheme_end(bytes@),
))]
fn scheme_width(bytes: &[u8]) -> Option<usize> {
    if byte_at(bytes, 0) == Some(b'h')
        && byte_at(bytes, 1) == Some(b't')
        && byte_at(bytes, 2) == Some(b't')
        && byte_at(bytes, 3) == Some(b'p')
        && byte_at(bytes, 4) == Some(b's')
        && byte_at(bytes, 5) == Some(b':')
        && byte_at(bytes, 6) == Some(b'/')
        && byte_at(bytes, 7) == Some(b'/')
    {
        Some(8)
    } else if byte_at(bytes, 0) == Some(b's')
        && byte_at(bytes, 1) == Some(b's')
        && byte_at(bytes, 2) == Some(b'h')
        && byte_at(bytes, 3) == Some(b':')
        && byte_at(bytes, 4) == Some(b'/')
        && byte_at(bytes, 5) == Some(b'/')
    {
        Some(6)
    } else {
        None
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(at =>
    requires lo <= hi <= bytes@.len(),
    ensures decision::first_at(bytes@, lo as int, hi as int, sep, at as int),
        decision::separator(bytes@, lo as int, hi as int, sep) == at,
))]
fn first_separator(bytes: &[u8], lo: usize, hi: usize, sep: u8) -> usize {
    let mut at = lo;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant lo <= at <= hi <= bytes@.len(),
            forall|j: int| lo <= j < at ==> #[trigger] bytes@[j] != sep,
        decreases hi - at,
    ))]
    while at < hi && byte_at(bytes, at) != Some(sep) {
        at = at.saturating_add(1);
    }
    #[cfg(inventory_verus)]
    proof! {
        decision::identify_separator(bytes@, lo as int, hi as int, sep, at as int);
    }
    at
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == decision::repository_is_admitted(bytes@),
))]
fn repository_ok(bytes: &[u8]) -> bool {
    let Some(start) = scheme_width(bytes) else {
        return false;
    };
    let slash = first_separator(bytes, start, bytes.len(), b'/');
    slash < bytes.len()
        && authority_range_ok(bytes, start, slash)
        && path_range_ok(bytes, slash.saturating_add(1), true)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted =>
    requires lo <= hi <= bytes@.len(),
    ensures admitted == decision::authority_is_admitted(bytes@, lo as int, hi as int),
))]
fn authority_range_ok(bytes: &[u8], lo: usize, hi: usize) -> bool {
    let colon = first_separator(bytes, lo, hi, b':');
    host_range_ok(bytes, lo, colon)
        && (colon == hi || port_range_ok(bytes, colon.saturating_add(1), hi))
}

#[cfg(kani)]
fn authority_ok(authority: &str) -> bool {
    authority_range_ok(authority.as_bytes(), 0, authority.len())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted =>
    requires lo <= hi <= bytes@.len(),
    ensures admitted == decision::host_is_admitted(bytes@, lo as int, hi as int),
))]
fn host_range_ok(bytes: &[u8], lo: usize, hi: usize) -> bool {
    if !decision::host_length_admitted(hi.saturating_sub(lo)) {
        return false;
    }
    let mut label = (0, false);
    let mut index = lo;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant lo <= index <= hi <= bytes@.len(), lo < hi,
            decision::label_suffix(bytes@, lo as int, index as int, label.0, label.1),
            forall|i: int| lo <= i < index ==> #[trigger] decision::host_position(bytes@, lo as int, i),
        decreases hi - index,
    ))]
    while index < hi {
        let Some(byte) = byte_at(bytes, index) else {
            return false;
        };
        #[cfg(inventory_verus)]
        proof! {
            decision::advance_host(bytes@, lo as int, index as int, label.0, label.1);
        }
        let Some(next) = advance_label(label, byte) else {
            return false;
        };
        label = next;
        index = index.saturating_add(1);
    }
    #[cfg(inventory_verus)]
    proof! {
        decision::complete_host(bytes@, lo as int, hi as int, label.0, label.1);
    }
    decision::label_complete(label.0, label.1)
}

#[cfg(kani)]
fn host_ok(host: &[u8]) -> bool {
    host_range_ok(host, 0, host.len())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == decision::label_step(label.0, label.1, byte),
))]
fn advance_label(label: (u8, bool), byte: u8) -> Option<(u8, bool)> {
    let (width, hyphen) = label;
    if byte == b'.' {
        return if decision::label_complete(width, hyphen) {
            Some((0, false))
        } else {
            None
        };
    }
    let dash = byte == b'-';
    let alphanumeric = matches!(byte, b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'Z');
    if width >= 63 || !(alphanumeric || (dash && width > 0)) {
        return None;
    }
    Some((width.saturating_add(1), dash))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted =>
    requires lo <= hi <= bytes@.len(),
    ensures admitted == decision::port_bytes_admitted(bytes@, lo as int, hi as int),
))]
fn port_range_ok(bytes: &[u8], lo: usize, hi: usize) -> bool {
    let digits = hi.saturating_sub(lo);
    let leading_zero = byte_at(bytes, lo) == Some(b'0');
    if !matches!(digits, 1..=5) || leading_zero {
        return false;
    }
    let mut value = 0u32;
    let mut index = lo;
    #[cfg(inventory_verus)]
    proof! { decision::decimal_start(bytes@, lo as int); }
    #[cfg_attr(inventory_verus, verus_spec(
        invariant lo <= index <= hi <= bytes@.len(), 1 <= digits <= 5,
            digits as int == hi as int - lo as int,
            value <= decision::decimal_max(index as int - lo as int),
            value as int == decision::decimal_value(bytes@, lo as int, index as int),
            forall|i: int| lo <= i < index ==> 48 <= #[trigger] bytes@[i] <= 57,
        decreases hi - index,
    ))]
    while index < hi {
        let Some(byte) = byte_at(bytes, index) else {
            return false;
        };
        if !matches!(byte, 48..=57) {
            return false;
        }
        #[cfg(inventory_verus)]
        proof! {
            decision::decimal_step(bytes@, lo as int, index as int);
            decision::decimal_max_step(index as int - lo as int);
        }
        value = value
            .saturating_mul(10)
            .saturating_add(u32::from(byte.saturating_sub(b'0')));
        index = index.saturating_add(1);
    }
    decision::port_admitted(digits, leading_zero, value)
}

#[cfg(kani)]
fn port_ok(port: &str) -> bool {
    port_range_ok(port.as_bytes(), 0, port.len())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == decision::validation_result(decision::revision_error(revision@)),
    (result is Ok) ==> decision::revision_width(revision@.len()),
))]
fn validate_revision_bytes(revision: &[u8]) -> Result<(), ProvenanceError> {
    if revision.is_empty() {
        return Err(ProvenanceError::IncompleteRevision);
    }
    if !matches!(revision.len(), 40 | 64) {
        #[cfg(inventory_verus)]
        proof! { decision::revision_wrong_width_is_rejected(revision@); }
        return Err(ProvenanceError::InvalidRevision);
    }
    let mut nonzero = false;
    let mut index = 0;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant index <= revision@.len(), decision::revision_width(revision@.len()),
            nonzero == decision::nonzero_prefix(revision@, index as int),
            forall|i: int| 0 <= i < index ==> decision::revision_digit(#[trigger] revision@[i]),
        decreases revision@.len() - index as int,
    ))]
    while index < revision.len() {
        let Some(byte) = byte_at(revision, index) else {
            return Err(ProvenanceError::InvalidRevision);
        };
        #[cfg(inventory_verus)]
        proof! { decision::revision_prefix_step(revision@, index as int); }
        match decision::advance_revision(nonzero, byte) {
            Some(next) => nonzero = next,
            None => return Err(ProvenanceError::InvalidRevision),
        }
        index = index.saturating_add(1);
    }
    if decision::revision_admitted(revision.len(), nonzero) {
        Ok(())
    } else {
        Err(ProvenanceError::InvalidRevision)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == decision::validation_result(decision::path_error(path@)),
))]
fn validate_path(path: &[u8]) -> Result<(), ProvenanceError> {
    if decision::byte_length_admitted(path.len(), MAX_ARTIFACT_PATH_BYTES)
        && path_range_ok(path, 0, false)
    {
        Ok(())
    } else {
        Err(ProvenanceError::InvalidArtifactPath)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires index < bytes@.len(),
    ensures result == decision::segment_head_admitted(bytes@, index as int),
))]
fn segment_head_ok(bytes: &[u8], index: usize) -> bool {
    match byte_at(bytes, index) {
        None | Some(b'/') => false,
        Some(b'.') => {
            let next = index.saturating_add(1);
            if next >= bytes.len() {
                return false;
            }
            match byte_at(bytes, next) {
                None | Some(b'/') => false,
                Some(b'.') => {
                    let end = next.saturating_add(1);
                    end < bytes.len() && byte_at(bytes, end) != Some(b'/')
                }
                Some(_) => true,
            }
        }
        Some(_) => true,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted =>
    requires lo <= bytes@.len(), lo == 0 || bytes@[lo as int - 1] == 47,
    ensures admitted == decision::path_range_admitted(bytes@, lo as int, location),
))]
fn path_range_ok(bytes: &[u8], lo: usize, location: bool) -> bool {
    if lo == bytes.len() || byte_at(bytes, bytes.len().saturating_sub(1)) == Some(b'/') {
        return false;
    }
    let mut index = lo;
    #[cfg(inventory_verus)]
    proof! { decision::initial_text_boundary(bytes@, lo as int, location); }
    #[cfg_attr(inventory_verus, verus_spec(
        invariant lo < bytes@.len(), lo <= index <= bytes@.len(),
            bytes@[bytes@.len() - 1] != 47,
            decision::text_boundary(bytes@, index as int, location),
            forall|i: int| lo <= i < index ==> #[trigger] decision::path_position(bytes@, lo as int, i, location),
        decreases bytes@.len() - index as int,
    ))]
    while index < bytes.len() {
        if (index == lo || byte_at(bytes, index.saturating_sub(1)) == Some(b'/'))
            && !segment_head_ok(bytes, index)
        {
            #[cfg(inventory_verus)]
            proof! { assert(!decision::path_position(bytes@, lo as int, index as int, location)); }
            return false;
        }
        let Some(width) = text_width(bytes, index, location) else {
            #[cfg(inventory_verus)]
            proof! { assert(!decision::path_position(bytes@, lo as int, index as int, location)); }
            return false;
        };
        #[cfg(inventory_verus)]
        proof! {
            assert(decision::path_position(bytes@, lo as int, index as int, location));
            decision::advance_text(bytes@, lo as int, index as int, location, width);
        }
        index = index.saturating_add(width);
    }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(width =>
    requires index < bytes@.len(), decision::text_boundary(bytes@, index as int, location),
    ensures width == decision::text_step(bytes@, index as int, location),
        (width is Some) == decision::text_byte_admitted(bytes@, index as int, location),
))]
fn text_width(bytes: &[u8], index: usize, location: bool) -> Option<usize> {
    #[cfg(inventory_verus)]
    proof! { decision::text_step_matches(bytes@, index as int, location); }
    let lead = byte_at(bytes, index)?;
    if lead < 128 {
        let admitted = if location {
            decision::repository_location_ascii_byte_admitted(lead)
        } else {
            !is_unsafe_path_scalar(u32::from(lead))
        };
        return if admitted { Some(1) } else { None };
    }
    let (width, value) = utf8_scalar(bytes, index, lead)?;
    let admitted = if location {
        is_iri_scalar(value) && !is_whitespace_scalar(value)
    } else {
        !is_unsafe_path_scalar(value)
    };
    if admitted { Some(width) } else { None }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == decision::continuation_value(bytes@, index as int),
))]
fn continuation_at(bytes: &[u8], index: usize) -> Option<u32> {
    match byte_at(bytes, index) {
        Some(byte @ 128..=191) => Some(u32::from(byte.saturating_sub(128))),
        _ => None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires index < bytes@.len(), bytes@[index as int] == lead,
    ensures result == decision::non_ascii_scalar(bytes@, index as int, lead),
))]
fn utf8_scalar(bytes: &[u8], index: usize, lead: u8) -> Option<(usize, u32)> {
    if !matches!(lead, 194..=244) {
        return None;
    }
    let first = index.saturating_add(1);
    #[cfg(inventory_verus)]
    proof! {
        reveal(decision::non_ascii_scalar);
        reveal(decision::scalar_value);
        reveal(decision::continuation_value);
        reveal(decision::continuation);
        vstd::slice::axiom_spec_len(bytes);
        assert(first == index as int + 1);
    }
    let a = continuation_at(bytes, first)?;
    #[cfg(inventory_verus)]
    proof! { assert(a <= 63 && first < bytes.len()); }
    if lead <= 223 {
        return Some((
            2,
            u32::from(lead.saturating_sub(192))
                .saturating_mul(64)
                .saturating_add(a),
        ));
    }
    if (lead == 224 && a < 32)
        || (lead == 237 && a >= 32)
        || (lead == 240 && a < 16)
        || (lead == 244 && a >= 16)
    {
        return None;
    }
    let second = first.saturating_add(1);
    let b = continuation_at(bytes, second)?;
    #[cfg(inventory_verus)]
    proof! { assert(b <= 63 && second < bytes.len()); }
    if lead <= 239 {
        let value = u32::from(lead.saturating_sub(224))
            .saturating_mul(4096)
            .saturating_add(a.saturating_mul(64))
            .saturating_add(b);
        return Some((3, value));
    }
    let c = continuation_at(bytes, second.saturating_add(1))?;
    #[cfg(inventory_verus)]
    proof! { assert(c <= 63); }
    let value = u32::from(lead.saturating_sub(240))
        .saturating_mul(262144)
        .saturating_add(a.saturating_mul(4096))
        .saturating_add(b.saturating_mul(64))
        .saturating_add(c);
    Some((4, value))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == decision::iri_ucschar(value),
))]
fn is_iri_scalar(value: u32) -> bool {
    matches!(
        value,
        0x00a0..=0xd7ff
            | 0xf900..=0xfdcf
            | 0xfdf0..=0xffef
            | 0x10000..=0x1fffd
            | 0x20000..=0x2fffd
            | 0x30000..=0x3fffd
            | 0x40000..=0x4fffd
            | 0x50000..=0x5fffd
            | 0x60000..=0x6fffd
            | 0x70000..=0x7fffd
            | 0x80000..=0x8fffd
            | 0x90000..=0x9fffd
            | 0xa0000..=0xafffd
            | 0xb0000..=0xbfffd
            | 0xc0000..=0xcfffd
            | 0xd0000..=0xdfffd
            | 0xe1000..=0xefffd
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == decision::whitespace(value),))]
fn is_whitespace_scalar(value: u32) -> bool {
    matches!(value, 9..=13 | 32 | 0x85 | 0xa0 | 0x1680 | 0x2000..=0x200a
        | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == decision::unsafe_path_scalar(value),))]
fn is_unsafe_path_scalar(value: u32) -> bool {
    matches!(value, 0..=31 | 127..=159 | 92 | 37)
}

#[cfg(kani)]
fn is_repository_location_char(c: char) -> bool {
    if c.is_ascii() {
        u8::try_from(c).is_ok_and(decision::repository_location_ascii_byte_admitted)
    } else {
        is_iri_ucschar(c)
    }
}

#[cfg(kani)]
fn is_iri_ucschar(c: char) -> bool {
    is_iri_scalar(u32::from(c))
}

#[cfg(kani)]
fn is_unsafe_identity_char(c: char) -> bool {
    is_whitespace_scalar(u32::from(c)) || is_unsafe_path_char(c)
}

#[cfg(kani)]
fn is_unsafe_path_char(c: char) -> bool {
    is_unsafe_path_scalar(u32::from(c))
}
