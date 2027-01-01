#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

pub(super) use super::nibble::{checked_nibble, identity_encoding_len, uppercase_hex_digit};
use crate::snapshot::s05::ResolutionStatus;

#[cfg(inventory_verus)]
verus! {
    pub(super) open spec fn safe_label_byte_spec(byte: u8) -> bool {
        (b'0' as int <= byte as int && byte as int <= b'9' as int)
            || (b'A' as int <= byte as int && byte as int <= b'Z' as int)
            || (b'a' as int <= byte as int && byte as int <= b'z' as int)
            || byte as int == b' ' as int
            || byte as int == b'_' as int
            || byte as int == b'.' as int
    }

    pub(super) open spec fn mermaid_delimiter_spec(byte: u8) -> bool {
        matches!(
            byte,
            b'%' | b'!' | b'"' | b'#' | b'$' | b'&' | b'\'' | b'(' | b')' | b'*' | b'+'
                | b',' | b'-' | b'/' | b':' | b';' | b'<' | b'=' | b'>' | b'?' | b'@'
                | b'[' | b'\\' | b']' | b'^' | b'`' | b'{' | b'|' | b'}' | b'~'
                | b'\t' | b'\n' | b'\r'
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub(super) enum EdgeStyle {
    Verified,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub(super) struct RouteDecision {
    pub(super) style: EdgeStyle,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(style => ensures
    style == match status {
        ResolutionStatus::VerifiedResolved => EdgeStyle::Verified,
        _ => EdgeStyle::Unknown,
    },
))]
pub(super) const fn edge_style(status: ResolutionStatus) -> EdgeStyle {
    match status {
        ResolutionStatus::VerifiedResolved => EdgeStyle::Verified,
        ResolutionStatus::Unresolved
        | ResolutionStatus::UnverifiedClaim
        | ResolutionStatus::VerifiedAmbiguous => EdgeStyle::Unknown,
    }
}

#[cfg_attr(flux, flux::sig(fn(status: ResolutionStatus) -> bool))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(unknown => ensures
    unknown == (status != ResolutionStatus::VerifiedResolved),
))]
pub(super) const fn unknown_style(status: ResolutionStatus) -> bool {
    !matches!(status, ResolutionStatus::VerifiedResolved)
}

#[cfg_attr(flux, flux::sig(fn(status: ResolutionStatus, has_target: bool) -> bool))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == ((status != ResolutionStatus::VerifiedResolved) != has_target),
    valid == ((status == ResolutionStatus::VerifiedResolved) == has_target),
))]
pub(super) const fn route_endpoints_consistent(status: ResolutionStatus, has_target: bool) -> bool {
    unknown_style(status) != has_target
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(decision => ensures
    decision.is_Some() == ((status != ResolutionStatus::VerifiedResolved) != has_target),
    decision.is_Some() == ((status == ResolutionStatus::VerifiedResolved) == has_target),
    decision matches Some(result) ==> result.style == (match status {
        ResolutionStatus::VerifiedResolved => EdgeStyle::Verified,
        _ => EdgeStyle::Unknown,
    }),
))]
pub(super) const fn route_decision(
    status: ResolutionStatus,
    has_target: bool,
) -> Option<RouteDecision> {
    if route_endpoints_consistent(status, has_target) {
        Some(RouteDecision {
            style: edge_style(status),
        })
    } else {
        None
    }
}

#[cfg_attr(flux, flux::sig(fn(byte: u8) -> bool))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(safe => ensures
    safe == safe_label_byte_spec(byte),
))]
pub(super) const fn safe_label_byte(byte: u8) -> bool {
    (b'0' <= byte && byte <= b'9')
        || (b'A' <= byte && byte <= b'Z')
        || (b'a' <= byte && byte <= b'z')
        || matches!(byte, b' ' | b'_' | b'.')
}

#[cfg_attr(flux, flux::sig(fn() -> u8))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(prefix => ensures
    prefix == b'%' as int,
))]
pub(super) const fn escape_prefix_byte() -> u8 {
    b'%'
}

#[cfg_attr(flux, flux::sig(fn(byte: u8) -> bool))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(delimiter => ensures
    delimiter == mermaid_delimiter_spec(byte),
))]
pub(super) const fn mermaid_delimiter(byte: u8) -> bool {
    matches!(
        byte,
        b'%' | b'!'
            | b'"'
            | b'#'
            | b'$'
            | b'&'
            | b'\''
            | b'('
            | b')'
            | b'*'
            | b'+'
            | b','
            | b'-'
            | b'/'
            | b':'
            | b';'
            | b'<'
            | b'='
            | b'>'
            | b'?'
            | b'@'
            | b'['
            | b'\\'
            | b']'
            | b'^'
            | b'`'
            | b'{'
            | b'|'
            | b'}'
            | b'~'
            | b'\t'
            | b'\n'
            | b'\r'
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub(super) enum LabelEmission {
    Literal(u8),
    Escaped(u8, u8),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(emission => ensures
    match emission {
        LabelEmission::Literal(value) => value == byte
            && safe_label_byte_spec(byte)
            && !mermaid_delimiter_spec(byte),
        LabelEmission::Escaped(high, low) => high == (byte >> 4u8)
            && low == (byte & 0x0fu8)
            && (mermaid_delimiter_spec(byte) || !safe_label_byte_spec(byte)),
    },
))]
pub(super) const fn label_emission(byte: u8) -> LabelEmission {
    if mermaid_delimiter(byte) || !safe_label_byte(byte) {
        LabelEmission::Escaped(byte >> 4u8, byte & 0x0fu8)
    } else {
        LabelEmission::Literal(byte)
    }
}
