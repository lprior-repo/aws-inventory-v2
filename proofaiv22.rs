use vstd::prelude::*;

#[cfg(inventory_verus)]
#[path = "crates/assessment/src/maps/mermaid/nibble.rs"]
mod nibble;

#[cfg(inventory_verus)]
#[path = "crates/assessment/src/snapshot/s05/resolution_status.rs"]
mod resolution_status;

#[cfg(inventory_verus)]
mod snapshot {
    pub mod s05 {
        pub use crate::resolution_status::ResolutionStatus;
    }
}

#[cfg(inventory_verus)]
use snapshot::s05::ResolutionStatus;

#[cfg(inventory_verus)]
#[path = "crates/assessment/src/maps/mermaid/decision.rs"]
mod decision;

verus! {

fn production_checked_nibble_matches_contract(byte: u8) {
    let digit = nibble::checked_nibble(byte);
    assert(digit.is_Some() == (byte <= 15));
    assert(match digit {
        Some(digit) => digit as int == byte as int,
        None => byte > 0x0f,
    });
}

fn production_checked_nibble_covers_hex_emission(byte: u8) {
    assert((byte >> 4u8) <= 15u8) by (bit_vector);
    assert((byte & 15u8) <= 15u8) by (bit_vector);
    let high_byte = byte >> 4;
    let low_byte = byte & 0x0f;
    let high = nibble::checked_nibble(high_byte);
    let low = nibble::checked_nibble(low_byte);
    assert(high.is_some() && low.is_some());
}

fn production_identity_encoding_len_is_exact(
    account: usize,
    region: usize,
    kind: usize,
    id: usize,
) {
    let len = nibble::identity_encoding_len(account, region, kind, id);
    assert(len.is_Some() ==> len.unwrap() as int == 4 + account as int + account as int
        + region as int + region as int + kind as int + kind as int + id as int + id as int);
}

fn production_render_mermaid_preserves_typed_edge_topology(
    status: ResolutionStatus,
    has_target: bool,
) {
    let route = decision::route_decision(status, has_target);
    assert(route.is_Some() == ((status == ResolutionStatus::VerifiedResolved) == has_target));
    assert(match route {
        Some(route) => route.style == match status {
            ResolutionStatus::VerifiedResolved => decision::EdgeStyle::Verified,
            _ => decision::EdgeStyle::Unknown,
        },
        None => true,
    });
    assert(match route {
        Some(route) => (route.style == decision::EdgeStyle::Verified) == has_target,
        None => true,
    });
}

fn production_write_text_escapes_delimiters_without_topology_change(byte: u8) {
    let prefix = decision::escape_prefix_byte();
    assert(prefix == b'%');
    assert((byte >> 4u8) <= 15u8) by (bit_vector);
    assert((byte & 0x0fu8) <= 15u8) by (bit_vector);
    let emission = decision::label_emission(byte);
    assert(match emission {
        decision::LabelEmission::Literal(value) => value == byte
            && decision::safe_label_byte_spec(byte)
            && !decision::mermaid_delimiter_spec(byte),
        decision::LabelEmission::Escaped(high, low) => high == (byte >> 4u8)
            && low == (byte & 0x0fu8)
            && high <= 15
            && low <= 15
            && (decision::mermaid_delimiter_spec(byte) || !decision::safe_label_byte_spec(byte)),
    });
    if decision::mermaid_delimiter(byte) {
        assert(match emission {
            decision::LabelEmission::Escaped(_, _) => true,
            decision::LabelEmission::Literal(_) => false,
        });
    }
    if decision::safe_label_byte(byte) && !decision::mermaid_delimiter(byte) {
        assert(match emission {
            decision::LabelEmission::Literal(value) => value == byte,
            decision::LabelEmission::Escaped(_, _) => false,
        });
    }
}

fn production_write_text_hex_emission_is_exact(byte: u8) {
    assert((byte >> 4u8) <= 15u8) by (bit_vector);
    assert((byte & 15u8) <= 15u8) by (bit_vector);
    let high = decision::uppercase_hex_digit(byte >> 4u8);
    let low = decision::uppercase_hex_digit(byte & 0x0fu8);
    assert(high.is_Some() && low.is_Some());
    assert(match high {
        Some(digit) => (digit >= 48 && digit <= 57) || (digit >= 65 && digit <= 70),
        None => false,
    });
    assert(match low {
        Some(digit) => (digit >= 48 && digit <= 57) || (digit >= 65 && digit <= 70),
        None => false,
    });
    assert(match high {
        Some(digit) => ((byte >> 4u8) <= 9 ==> digit as int == 48 + (byte >> 4u8) as int)
            && ((byte >> 4u8) > 9 ==> digit as int == 55 + (byte >> 4u8) as int),
        None => false,
    });
    assert(match low {
        Some(digit) => ((byte & 0x0fu8) <= 9 ==> digit as int == 48 + (byte & 0x0fu8) as int)
            && ((byte & 0x0fu8) > 9 ==> digit as int == 55 + (byte & 0x0fu8) as int),
        None => false,
    });
}

} // verus!
fn main() {}
