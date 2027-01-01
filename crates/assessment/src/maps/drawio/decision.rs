#[cfg(inventory_verus)]
use vstd::prelude::*;

pub(super) const NODE_PIXEL_WIDTH: usize = 160;
pub(super) const NODE_PIXEL_HEIGHT: usize = 60;
pub(super) const NODE_HORIZONTAL_GAP: usize = 40;
pub(super) const NODE_VERTICAL_GAP: usize = 40;
pub(super) const NODE_COLUMN_PITCH: usize = NODE_PIXEL_WIDTH + NODE_HORIZONTAL_GAP;
pub(super) const NODE_ROW_PITCH: usize = NODE_PIXEL_HEIGHT + NODE_VERTICAL_GAP;
#[cfg(not(inventory_verus))]
pub(super) const IDENTITY_LENGTH_DIGITS: usize = std::mem::size_of::<usize>() * 2;
const _: () = {
    assert!(NODE_COLUMN_PITCH >= NODE_PIXEL_WIDTH);
    assert!(NODE_ROW_PITCH >= NODE_PIXEL_HEIGHT);
};

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(current: usize, next: usize) -> Option<usize[current + next]>[current + next <= usize::MAX]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result matches Some(sum) ==> sum as int == current as int + next as int,
    result matches Some(_) <==> (current as int + next as int <= usize::MAX as int),
))]
pub(super) fn checked_label_total(current: usize, next: usize) -> Option<usize> {
    current.checked_add(next)
}

#[cfg_attr(flux, flux::sig(fn(actual: usize, limit: usize) -> bool[actual <= limit]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures admitted == (actual <= limit)))]
pub(super) fn output_admitted(actual: usize, limit: usize) -> bool {
    actual <= limit
}

#[cfg_attr(flux, flux::sig(fn(value: u32, minimum: u32, maximum: u32) -> bool[minimum <= maximum && minimum <= value && value <= maximum]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(in_range => ensures in_range == (minimum <= maximum && minimum <= value && value <= maximum)))]
fn within_inclusive_range(value: u32, minimum: u32, maximum: u32) -> bool {
    minimum <= maximum && minimum <= value && value <= maximum
}

#[cfg_attr(flux, flux::sig(fn(value: u32) -> bool[value == 9 || value == 10 || value == 13 || (32 <= value && value <= 0xd7ff) || (0xe000 <= value && value <= 0xfffd) || (0x10000 <= value && value <= 0x10ffff)]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures admitted == xml_character_admitted_spec(value)))]
pub(super) fn xml_character_admitted(value: u32) -> bool {
    value == 9
        || value == 10
        || value == 13
        || within_inclusive_range(value, 32, 0xd7ff)
        || within_inclusive_range(value, 0xe000, 0xfffd)
        || within_inclusive_range(value, 0x10000, 0x10ffff)
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub(super) enum XmlEscapeKind {
    Ampersand,
    LessThan,
    GreaterThan,
    DoubleQuote,
    Apostrophe,
    Plain,
}

#[cfg(inventory_verus)]
verus! {
    pub(super) const IDENTITY_LENGTH_DIGITS: usize = usize::BITS as usize / 4;

    pub(super) open spec fn xml_character_admitted_spec(value: u32) -> bool {
        value == 9 || value == 10 || value == 13
            || (32 <= value && value <= 0xd7ff)
            || (0xe000 <= value && value <= 0xfffd)
            || (0x10000 <= value && value <= 0x10ffff)
    }

    pub(super) open spec fn xml_escape_kind_spec(value: u32) -> Option<XmlEscapeKind> {
        if !xml_character_admitted_spec(value) {
            None
        } else {
            Some(match value {
                0x26 => XmlEscapeKind::Ampersand,
                0x3c => XmlEscapeKind::LessThan,
                0x3e => XmlEscapeKind::GreaterThan,
                0x22 => XmlEscapeKind::DoubleQuote,
                0x27 => XmlEscapeKind::Apostrophe,
                _ => XmlEscapeKind::Plain,
            })
        }
    }

    pub(super) open spec fn escaped_xml_character_size_spec(value: u32) -> Option<usize> {
        match xml_escape_kind_spec(value) {
            None => None,
            Some(XmlEscapeKind::Ampersand) => Some(5),
            Some(XmlEscapeKind::LessThan | XmlEscapeKind::GreaterThan) => Some(4),
            Some(XmlEscapeKind::DoubleQuote | XmlEscapeKind::Apostrophe) => Some(6),
            Some(XmlEscapeKind::Plain) => Some(if value <= 0x7f { 1 }
                else if value <= 0x7ff { 2 } else if value <= 0xffff { 3 } else { 4 }),
        }
    }

    pub(super) open spec fn xml_escape_entity_present_spec(value: u32) -> bool {
        matches!(xml_escape_kind_spec(value), Some(XmlEscapeKind::Ampersand
            | XmlEscapeKind::LessThan | XmlEscapeKind::GreaterThan
            | XmlEscapeKind::DoubleQuote | XmlEscapeKind::Apostrophe))
    }

    pub(super) open spec fn hexadecimal_nibble_spec(value: u8) -> u8 {
        match value {
            0 => b'0',
            1 => b'1',
            2 => b'2',
            3 => b'3',
            4 => b'4',
            5 => b'5',
            6 => b'6',
            7 => b'7',
            8 => b'8',
            9 => b'9',
            10 => b'a',
            11 => b'b',
            12 => b'c',
            13 => b'd',
            14 => b'e',
            15 => b'f',
            _ => b'0',
        }
    }

    pub(super) open spec fn hexadecimal_byte_digits_spec(value: u8) -> (u8, u8) {
        (hexadecimal_nibble_spec(value >> 4), hexadecimal_nibble_spec(value & 0x0f))
    }

    pub(super) open spec fn hexadecimal_usize_nibble_spec(value: usize) -> u8 {
        match value {
            0 => b'0',
            1 => b'1',
            2 => b'2',
            3 => b'3',
            4 => b'4',
            5 => b'5',
            6 => b'6',
            7 => b'7',
            8 => b'8',
            9 => b'9',
            10 => b'a',
            11 => b'b',
            12 => b'c',
            13 => b'd',
            14 => b'e',
            15 => b'f',
            _ => b'0',
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(kind => ensures
    kind.is_some() == xml_escape_kind_spec(value).is_some(),
    kind matches Some(actual) ==> actual == match xml_escape_kind_spec(value) {
        Some(expected) => expected,
        None => XmlEscapeKind::Plain,
    },
))]
pub(super) fn xml_escape_kind(value: u32) -> Option<XmlEscapeKind> {
    if !xml_character_admitted(value) {
        return None;
    }
    Some(match value {
        0x26 => XmlEscapeKind::Ampersand,
        0x3c => XmlEscapeKind::LessThan,
        0x3e => XmlEscapeKind::GreaterThan,
        0x22 => XmlEscapeKind::DoubleQuote,
        0x27 => XmlEscapeKind::Apostrophe,
        _ => XmlEscapeKind::Plain,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(entity => ensures
    entity.is_some() == xml_escape_entity_present_spec(value),
))]
pub(super) fn xml_escape_entity(value: u32) -> Option<&'static str> {
    match xml_escape_kind(value)? {
        XmlEscapeKind::Ampersand => Some("&amp;"),
        XmlEscapeKind::LessThan => Some("&lt;"),
        XmlEscapeKind::GreaterThan => Some("&gt;"),
        XmlEscapeKind::DoubleQuote => Some("&quot;"),
        XmlEscapeKind::Apostrophe => Some("&apos;"),
        XmlEscapeKind::Plain => None,
    }
}

#[cfg_attr(flux, flux::sig(fn(index: usize, spacing: usize) -> Option<usize[index * spacing]>[index * spacing <= usize::MAX]))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result matches Some(product) ==> product as int == index as int * spacing as int,
))]
pub(crate) fn coordinate(index: usize, spacing: usize) -> Option<usize> {
    index.checked_mul(spacing)
}

#[cfg_attr(flux, flux::sig(fn(count: usize) -> bool[count <= 64]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures admitted == (count <= 64)))]
pub(super) fn evidence_count_admitted(count: usize) -> bool {
    count <= 64
}

#[derive(Clone, Copy)]
#[cfg_attr(inventory_verus, verus_verify)]
pub(super) struct DirectedEndpoints<'a> {
    pub(super) source: [&'a str; 4],
    pub(super) target: Option<[&'a str; 4]>,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.source[0] == source[0],
    result.source[1] == source[1],
    result.source[2] == source[2],
    result.source[3] == source[3],
    result.target.is_some() == target.is_some(),
    result.target matches Some(rendered) ==> *target matches Some(actual)
        && rendered[0] == actual[0]
        && rendered[1] == actual[1]
        && rendered[2] == actual[2]
        && rendered[3] == actual[3],
    result.target matches None ==> *target matches None,
))]
fn directed_endpoint<'a>(
    source: &[&'a str; 4],
    target: &Option<[&'a str; 4]>,
) -> DirectedEndpoints<'a> {
    DirectedEndpoints {
        source: *source,
        target: *target,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.source[0] == source[0],
    result.source[1] == source[1],
    result.source[2] == source[2],
    result.source[3] == source[3],
    result.target.is_some() == target.is_some(),
    result.target matches Some(rendered) ==> *target matches Some(actual)
        && rendered[0] == actual[0]
        && rendered[1] == actual[1]
        && rendered[2] == actual[2]
        && rendered[3] == actual[3],
    result.target matches None ==> *target matches None,
))]
fn directed_endpoints_from_source<'a>(
    source: &[&'a str; 4],
    target: &Option<[&'a str; 4]>,
) -> DirectedEndpoints<'a> {
    directed_endpoint(source, target)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.source[0] == source[0],
    result.source[1] == source[1],
    result.source[2] == source[2],
    result.source[3] == source[3],
    result.target matches Some(rendered)
        && rendered[0] == target[0]
        && rendered[1] == target[1]
        && rendered[2] == target[2]
        && rendered[3] == target[3],
))]
pub(super) fn directed_endpoints_from_targets<'a>(
    source: &[&'a str; 4],
    target: &[&'a str; 4],
) -> DirectedEndpoints<'a> {
    directed_endpoint(source, &Some(*target))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == source.is_some(),
    result matches Some(endpoints) ==> *source matches Some(actual)
        && endpoints.source[0] == actual[0]
        && endpoints.source[1] == actual[1]
        && endpoints.source[2] == actual[2]
        && endpoints.source[3] == actual[3],
    result matches Some(endpoints) ==> *target matches Some(actual)
        ==> endpoints.target matches Some(rendered)
            && rendered[0] == actual[0]
            && rendered[1] == actual[1]
            && rendered[2] == actual[2]
            && rendered[3] == actual[3],
    result matches Some(endpoints) ==> target.is_none() ==> endpoints.target.is_none(),
))]
pub(super) fn directed_endpoints<'a>(
    source: &Option<[&'a str; 4]>,
    target: &Option<[&'a str; 4]>,
) -> Option<DirectedEndpoints<'a>> {
    match (source, target) {
        (Some(present_source), Some(present_target)) => Some(directed_endpoints_from_targets(
            present_source,
            present_target,
        )),
        (Some(present_source), None) => Some(directed_endpoints_from_source(present_source, &None)),
        (None, _) => None,
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(current: usize, component_size: usize) -> Option<usize[current + component_size]>[current + component_size <= usize::MAX]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result matches Some(end) ==> end as int == current as int + component_size as int,
    result matches Some(_) <==> (current as int + component_size as int <= usize::MAX as int),
))]
pub(super) fn checked_identity_end_from_component(
    current: usize,
    component_size: usize,
) -> Option<usize> {
    current.checked_add(component_size)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result matches Some(end) ==> end as int == current as int + length as int * 2 + IDENTITY_LENGTH_DIGITS as int + 1,
    result matches Some(end) ==> end > current,
    result matches Some(_) <==> (current as int + length as int * 2 + IDENTITY_LENGTH_DIGITS as int + 1 <= usize::MAX as int),
))]
pub(super) fn checked_identity_end(current: usize, length: usize) -> Option<usize> {
    let component_size = identity_component_size(length)?;
    checked_identity_end_from_component(current, component_size)
}

#[cfg_attr(flux, flux::sig(fn(value: usize) -> u8{v: (48 <= v && v <= 57) || (97 <= v && v <= 102)}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == hexadecimal_usize_nibble_spec(value),
    result >= 48 && result <= 57 || result >= 97 && result <= 102,
))]
pub(super) fn hexadecimal_usize_nibble(value: usize) -> u8 {
    match value {
        0 => b'0',
        1 => b'1',
        2 => b'2',
        3 => b'3',
        4 => b'4',
        5 => b'5',
        6 => b'6',
        7 => b'7',
        8 => b'8',
        9 => b'9',
        10 => b'a',
        11 => b'b',
        12 => b'c',
        13 => b'd',
        14 => b'e',
        15 => b'f',
        _ => b'0',
    }
}

#[cfg_attr(flux, flux::sig(fn(length: usize, position: usize) -> Option<u8{v: (48 <= v && v <= 57) || (97 <= v && v <= 102)}>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == ((position as int) < IDENTITY_LENGTH_DIGITS as int),
    result matches Some(digit) ==> digit >= 48 && digit <= 57 || digit >= 97 && digit <= 102,
))]
pub(super) fn significant_length_hex_digit(length: usize, position: usize) -> Option<u8> {
    if position >= IDENTITY_LENGTH_DIGITS {
        return None;
    }
    let position_from_end = position.checked_add(1)?;
    let remaining = IDENTITY_LENGTH_DIGITS.checked_sub(position_from_end)?;
    let shift = remaining.checked_mul(4)?;
    let nibble = (length >> shift) & 0x0f;
    Some(hexadecimal_usize_nibble(nibble))
}

#[cfg_attr(flux, flux::sig(fn(length: usize, position: usize) -> Option<u8{v: (48 <= v && v <= 57) || (97 <= v && v <= 102)}>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result matches Some(digit) ==> digit >= 48 && digit <= 57 || digit >= 97 && digit <= 102,
    result matches Some(_) <==> ((position as int) < IDENTITY_LENGTH_DIGITS as int),
))]
pub(super) fn identity_length_hex_digit(length: usize, position: usize) -> Option<u8> {
    significant_length_hex_digit(length, position)
}

#[cfg_attr(flux, flux::sig(fn(value: u8) -> (u8, u8)))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == hexadecimal_byte_digits_spec(value),
))]
pub(super) fn hexadecimal_byte_digits(value: u8) -> (u8, u8) {
    (
        hexadecimal_nibble(value >> 4),
        hexadecimal_nibble(value & 0x0f),
    )
}

#[cfg_attr(flux, flux::sig(fn(value: u8) -> u8{v: (48 <= v && v <= 57) || (97 <= v && v <= 102)}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == hexadecimal_nibble_spec(value),
))]
pub(super) fn hexadecimal_nibble(value: u8) -> u8 {
    match value {
        0 => b'0',
        1 => b'1',
        2 => b'2',
        3 => b'3',
        4 => b'4',
        5 => b'5',
        6 => b'6',
        7 => b'7',
        8 => b'8',
        9 => b'9',
        10 => b'a',
        11 => b'b',
        12 => b'c',
        13 => b'd',
        14 => b'e',
        15 => b'f',
        _ => b'0',
    }
}

#[cfg_attr(flux, flux::sig(fn(length: usize) -> bool[length <= (usize::MAX - (IDENTITY_LENGTH_DIGITS + 1)) / 2]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(fits => ensures fits == (length as int * 2 + IDENTITY_LENGTH_DIGITS as int + 1 <= usize::MAX as int)))]
pub(super) fn identity_component_fits(length: usize) -> bool {
    let maximum_payload_length = (usize::MAX - (IDENTITY_LENGTH_DIGITS + 1)) / 2;
    length <= maximum_payload_length
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result matches Some(size) ==> size as int == length as int * 2 + IDENTITY_LENGTH_DIGITS as int + 1,
    result matches Some(_) <==> (length as int * 2 + IDENTITY_LENGTH_DIGITS as int + 1 <= usize::MAX as int),
))]
pub(super) fn identity_component_size(length: usize) -> Option<usize> {
    if !identity_component_fits(length) {
        return None;
    }
    length
        .checked_mul(2)?
        .checked_add(IDENTITY_LENGTH_DIGITS.checked_add(1)?)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (1 + 2 * (fields[0].len() as int + fields[1].len() as int
        + fields[2].len() as int + fields[3].len() as int)
        + 4 * (IDENTITY_LENGTH_DIGITS as int + 1) <= usize::MAX as int),
    result matches Some(size) ==> size as int == 1
        + 2 * (fields[0].len() as int + fields[1].len() as int
            + fields[2].len() as int + fields[3].len() as int)
        + 4 * (IDENTITY_LENGTH_DIGITS as int + 1),
))]
pub(super) fn identity_fields_size(fields: &[&str; 4]) -> Option<usize> {
    let first = checked_identity_end(1, fields[0].len())?;
    let second = checked_identity_end(first, fields[1].len())?;
    let third = checked_identity_end(second, fields[2].len())?;
    checked_identity_end(third, fields[3].len())
}

#[cfg_attr(flux, flux::sig(fn(value: u32) -> Option<usize>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == escaped_xml_character_size_spec(value),
))]
pub(super) fn escaped_xml_character_size(value: u32) -> Option<usize> {
    match xml_escape_kind(value)? {
        XmlEscapeKind::Ampersand => Some(5),
        XmlEscapeKind::LessThan | XmlEscapeKind::GreaterThan => Some(4),
        XmlEscapeKind::DoubleQuote | XmlEscapeKind::Apostrophe => Some(6),
        XmlEscapeKind::Plain => Some(if value <= 0x7f {
            1
        } else if value <= 0x7ff {
            2
        } else if value <= 0xffff {
            3
        } else {
            4
        }),
    }
}

#[derive(Clone, Copy)]
#[cfg_attr(inventory_verus, verus_verify)]
pub(super) struct XmlCharacterEmission {
    pub(super) kind: XmlEscapeKind,
    pub(super) entity: Option<&'static str>,
    pub(super) byte_len: usize,
}

#[cfg_attr(flux, flux::sig(fn(value: u32) -> Option<XmlCharacterEmission>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == xml_character_admitted_spec(value),
    result matches Some(emission) ==> emission.kind == match xml_escape_kind_spec(value) {
        Some(kind) => kind,
        None => XmlEscapeKind::Plain,
    },
    result matches Some(emission) ==> emission.byte_len == match escaped_xml_character_size_spec(value) {
        Some(size) => size,
        None => 0,
    },
    result matches Some(emission) ==> emission.entity.is_some() == xml_escape_entity_present_spec(value),
))]
pub(super) fn xml_character_emission(value: u32) -> Option<XmlCharacterEmission> {
    let kind = xml_escape_kind(value)?;
    let byte_len = escaped_xml_character_size(value)?;
    let entity = xml_escape_entity(value);
    Some(XmlCharacterEmission {
        kind,
        entity,
        byte_len,
    })
}

#[cfg(kani)]
mod proofs {
    use super::{
        checked_label_total, coordinate, evidence_count_admitted, output_admitted,
        xml_character_admitted,
    };

    #[kani::proof]
    fn label_sum_is_checked_and_output_comparison_is_exact() {
        let current: usize = kani::any();
        let next: usize = kani::any();
        let result = checked_label_total(current, next);
        assert_eq!(result, current.checked_add(next));
        let limit: usize = kani::any();
        assert_eq!(output_admitted(current, limit), current <= limit);
        kani::cover!(current == 0 && next == 0 && result == Some(0));
        kani::cover!(current == usize::MAX && next == 1 && result.is_none());
        kani::cover!(current == limit && output_admitted(current, limit));
        kani::cover!(current > limit && !output_admitted(current, limit));
        kani::cover!(xml_character_admitted(9));
        kani::cover!(!xml_character_admitted(0));
        kani::cover!(xml_character_admitted(0x10ffff));
        kani::cover!(!xml_character_admitted(0x110000));
        kani::cover!(coordinate(3, 200) == Some(600));
        kani::cover!(coordinate(usize::MAX, 2).is_none());
        kani::cover!(evidence_count_admitted(64));
        kani::cover!(!evidence_count_admitted(65));
    }
}
